"""Real ZIP/SpreadsheetML packages generated locally; no official capture or oracle."""
from copy import deepcopy
from fractions import Fraction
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
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "fpline-coupon/tools"))
import replay_rm26 as replay


def sha(data):
    return hashlib.sha256(data).hexdigest()


def report_json(data):
    """Require an unambiguous object independent of the workbook reader."""
    def unique(pairs):
        result = dict(pairs)
        if len(result) != len(pairs):
            raise AssertionError("duplicate key in result JSON")
        return result

    try:
        result = json.loads(data, object_pairs_hook=unique)
    except ValueError as error:
        raise AssertionError(f"invalid result JSON ({len(data)} bytes)") from error
    if not isinstance(result, dict):
        raise AssertionError("expected one JSON result object")
    return result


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


def review_fixture(accession, edit=None):
    def add_exclusion(parts):
        if edit is not None:
            edit(parts)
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

    def test_live_elibrary_file_list_binds_the_same_identity(self):
        # Field names as served by /eLibraryWebAPI/api/File/GetFileListFromP8/{accession} on 2026-12-23: a DataList
        # of every file in the accession (the order document and the workbook) plus ErrorList, and no docket.
        for accession in reader.PROFILES:
            _, receipt, _ = review_fixture(accession)
            row = dict(ID=receipt["file_id"], Orig_File_Name=receipt["file_name"], File_Size_Num=receipt["byte_size"],
                       Availability_Mode="P", Accession_Number=accession, File_ID=0, Docket_List=[],
                       MimeType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
            order = dict(row, ID="8D4DD23A-8B0A-CE59-9714-9AA1AEC00000", Orig_File_Name="order.docx",
                         File_Size_Num=91_136, MimeType="application/msword")
            listing = dict(DataList=[order, row], ErrorList=[])
            reader.check_listing(json.dumps(listing), receipt)
            reader.check_listing(json.dumps(dict(listing, ErrorList=None)), receipt)
            for wrong in [dict(listing, ErrorList=["file service unavailable"]), dict(listing, DataList=[order]),
                          dict(listing, DataList=[order, row, row]), dict(listing, DataList="rows"),
                          dict(listing, DataList=[dict(order, Accession_Number="20251120-3019"), row]),
                          dict(listing, _fixture_notice="synthetic")]:
                with self.subTest(accession=accession, wrong=sorted(wrong)), self.assertRaises(ValueError):
                    reader.check_listing(json.dumps(wrong), receipt)
            for key, other in [("ID", "other"), ("Availability_Mode", "C"), ("Orig_File_Name", "replacement.xlsx"),
                               ("File_Size_Num", row["File_Size_Num"] - 1), ("Accession_Number", "other")]:
                with self.subTest(accession=accession, field=key), self.assertRaises(ValueError):
                    reader.check_listing(json.dumps(dict(listing, DataList=[order, {**row, key: other}])), receipt)
            with self.assertRaises(ValueError):
                reader.check_listing(json.dumps(listing), dict(receipt, docket="RM26-7-000"))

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
                self.assertEqual(report_json(reader.encode_report(report))["ppi_series"]["value"], expected)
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
            self.assertEqual(report_json(success.stdout)["source_sha256"], sha(blob))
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



# Algebraic controls only. Invented filers have annual growth of exactly 100%
# in the band. PPI end = (2 - target_pp / 100)^5 rounded to 14 places.
# Never use these generated bytes or CIDs as an official capture.
SYNTHETIC = {
    "nopr": ("20251120-3018", "Exhibit 1", "C11", 196, "-0.01423294048624",
             "-88955878039/62500000000", "33.15495710787159", "3315495710787159/100000000000000", "-1.42"),
    "final": ("20260424-4000", "Exh1", "D12", 195, "-0.00547985307557",
              "-547985307557/1000000000000", "32.44079714038044", "811019928509511/25000000000000", "-0.55"),
}


def synthetic_review(review):
    accession, sheet, address, count, answer, target, ppi, ratio, _ = SYNTHETIC[review]

    def edit(parts):
        name = "xl/worksheets/inputs.xml"
        table = ET.fromstring(parts[name])
        for row in table.findall(reader.SHEET + "sheetData/" + reader.SHEET + "row"):
            n = int(row.attrib["r"])
            factor = 31 if n <= 20 else 33 if n > count - 20 else 32
            values = {"B": "1", "C": "1", "D": str(factor), "E": "1", "L": str(factor - 1),
                      "F": "1", "G": ppi, "H": "30.5" if count == 196 else "30.4",
                      "I": "31.5" if count == 196 else "31.6"}
            for cell in row.findall(reader.SHEET + "c"):
                col = cell.attrib["r"].rstrip("0123456789")
                if col in values:
                    cell.find(reader.SHEET + "v").text = values[col]
        parts[name] = ET.tostring(table)
        name = "xl/worksheets/odd.xml"
        parts[name] = parts[name].replace("-1.23400E-2", answer)

    book, receipt, mapping = review_fixture(accession, edit)
    report = physical(book, receipt, mapping)
    report["eligible"].reverse()
    tolerance = {"schema": "fpline.rm26-tolerance/1", "id": "synthetic.tol",
                 "unit": "percentage_points", "absolute": "1/1000000000"}
    files = {"workbook": book, "mapping": json.dumps(mapping).encode(),
             "report": reader.encode_report(report), "tolerance": reader.encode_report(tolerance)}
    oracle = {"schema": "fpline.rm26-oracle/1", "id": "synthetic." + review, "accession": accession,
              "answer_worksheet": sheet, "answer_cell": address, "expected_pp": target,
              "ppi_base": "1/1", "ppi_end": ratio, "rows": [], "retained_cids": [],
              **{role + "_sha256": sha(content) for role, content in files.items()}}
    factors = [31] * 20 + [32] * (count - 40) + [33] * 20
    for n, factor in enumerate(factors, start=1):
        cid = f"C{n:06d}"
        oracle["rows"].append({"cid": cid, "base_cost": "1/1", "end_cost": f"{factor}/1",
                               "base_barrel_miles": "1/1", "end_barrel_miles": "1/1"})
        if factor == 32:
            oracle["retained_cids"].append(cid)
    files["receipt"] = reader.encode_report(receipt)
    files["oracle"] = reader.encode_report(oracle)
    return files


class BlsReview(unittest.TestCase):
    @staticmethod
    def response(year, last="13.000", wrapped=False):
        rows = [dict(period=f"M{i:02}", year=str(year), value="1.000", footnotes=[{}]) for i in range(1, 12)]
        rows.append(dict(period="M12", year=str(year), value=last, footnotes=[dict(code="P", text="Preliminary")]))
        rows.append(dict(period="M13", year=str(year), value="N/A", footnotes=[]))
        results = {"series": [dict(seriesID="ADJUSTED", data=[]), dict(seriesID="SYNTHETIC-PPI", data=rows[::-1])]}
        return dict(status="REQUEST_SUCCEEDED", message=[], Results=[results] if wrapped else results)

    def test_bls_selects_only_ordinary_months_of_the_workbook_series(self):
        for wrapped in (True, False):
            raw = reader.encode_report(self.response(2024, wrapped=wrapped))
            self.assertEqual(replay.bls_year(raw, "SYNTHETIC-PPI", 2024), (2, [12]))
            with self.assertRaisesRegex(ValueError, "missing ordinary"):
                replay.bls_year(raw, "SYNTHETIC-PPI", 2019)
        for field, wrong, error in [("value", "N/A", "invalid BLS index"), ("value", "0", "invalid BLS index"),
                                    ("period", "M11", "duplicate"), ("period", "M00", "invalid BLS month"),
                                    ("footnotes", [dict(code="X", text="other")], "unknown BLS footnote")]:
            document = self.response(2024)
            document["Results"]["series"][1]["data"][1][field] = wrong
            with self.subTest(field=field, wrong=wrong), self.assertRaisesRegex(ValueError, error):
                replay.bls_year(reader.encode_report(document), "SYNTHETIC-PPI", 2024)

    def test_bls_rejects_duplicate_series_and_sum_outside_checked_range(self):
        document = self.response(2024)
        series = document["Results"]["series"]
        series.append(deepcopy(series[1]))
        with self.assertRaisesRegex(ValueError, "one matching"):
            replay.bls_year(reader.encode_report(document), "SYNTHETIC-PPI", 2024)
        raw = reader.encode_report(self.response(2024, str(2**127 - 1)))
        with self.assertRaisesRegex(ValueError, "sum outside"):
            replay.bls_year(raw, "SYNTHETIC-PPI", 2024)

    def test_saved_bls_diagnostic_is_bound_to_both_releases_and_the_decision(self):
        # Independent field-level inputs. They convey no release or service authority.
        root = Path(tempfile.mkdtemp(prefix="rm26-bls-control-"))
        report = dict(ppi_series=dict(value="SYNTHETIC-PPI"), ppi_base=dict(value="1"), ppi_end=dict(value="1.25"))
        binding = dict(cut=dict(sequence=8, at=80), ppi_releases={})
        for role in replay.ROLES:
            binding[role] = dict(world="shp.fixture", sha256=sha(role.encode()))
        comparison = dict(role="report_only", status="compared", affects_arithmetic=False,
                          calendar="calendar_year", parser_id="bls.ppi.api-json@1")
        paths = (root / "base", root / "end")
        for path, role, year, last, cell, mean, delta, seq in (
                (paths[0], "base", 2019, "1.0", "1/1", "1/1", "0/1", 5),
                (paths[1], "end", 2024, "13.0", "5/4", "2/1", "-3/4", 6)):
            raw = reader.encode_report(self.response(year, last))
            path.write_bytes(raw)
            commit = dict(context="CELL-SRC", seq=seq, digest=sha(str(seq).encode()))
            binding["ppi_releases"][role] = dict(source=sha(raw), vintage="synthetic", publication=[1, 2],
                available_to_decider=[20, 30], capture=dict(sha256=sha(raw), committed=commit, world="shp.fixture"))
            comparison[role] = dict(year=year, sequence=seq, receipt_digest=commit["digest"],
                sha256=sha(raw), release_pin="a"*64, vintage_sha256=sha(b"synthetic"), publication=[1, 2],
                available_to_decider=[60, 60], month_count=12, preliminary_months=[12], cell_exact=cell,
                raw_monthly_mean_exact=mean, cell_minus_mean_exact=delta, matches=role == "base")
        def check(value, files=paths):
            return replay.check_bls({"ppi_cell_vs_bls": value}, report, binding, files)
        observed = check(comparison)
        self.assertEqual(observed["end"]["cell_minus_mean_exact"], "-3/4")
        self.assertIs(observed["affects_arithmetic"], False)
        with self.assertRaisesRegex(ValueError, "both --bls"):
            check(comparison, (None, None))
        for key, value in [("year", 2019), ("matches", True), ("cell_minus_mean_exact", "3/4"),
                           ("vintage_sha256", "b"*64), ("available_to_decider", [81, 81]),
                           ("preliminary_months", []), ("receipt_digest", "c"*64)]:
            other = deepcopy(comparison)
            other["end"][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                check(other)
        with self.assertRaisesRegex(ValueError, "report only"):
            check(dict(comparison, affects_arithmetic=True))
        with self.assertRaisesRegex(ValueError, "partial"):
            check(dict(comparison, status="unavailable"), (None, None))
        paths[1].write_bytes(reader.encode_report(self.response(2024, "14.0")))
        with self.assertRaisesRegex(ValueError, "end BLS SHA-256"):
            check(comparison)

        # One multi-year response is valid only under one release declaration.
        both = self.response(2019, "1.0")
        both["Results"]["series"][1]["data"].extend(self.response(2024)["Results"]["series"][1]["data"])
        raw = reader.encode_report(both)
        path = root / "both"
        path.write_bytes(raw)
        shared = binding["ppi_releases"]["base"]
        shared["source"] = shared["capture"]["sha256"] = sha(raw)
        binding["ppi_releases"]["end"] = deepcopy(shared)
        for role in ("base", "end"):
            comparison[role].update(sha256=sha(raw), sequence=5, receipt_digest=shared["capture"]["committed"]["digest"])
        self.assertEqual(check(comparison, (path, path))["end"]["cell_minus_mean_exact"], "-3/4")
        comparison["end"]["release_pin"] = "b" * 64
        with self.assertRaisesRegex(ValueError, "one release declaration"):
            check(comparison, (path, path))


class IndependentReplay(unittest.TestCase):
    def test_base_weights_and_separate_roots_survive_scaling_and_permutation(self):
        # Retain 78 factors of 32 (weight 3) and 78 of 243 (weight 1).
        # The three factors are 137.5, 137.5 and 84.75. The target below is
        # 100 * (2 * 137.5**0.2 + 84.75**0.2 - 3) / 3 rounded to 12 places.
        expected = Fraction("159.475708518079")
        factors = [1]*20 + [32]*78 + [243]*78 + [1024]*20
        results = []
        for scale in (1, 1000):
            report = known_answer_fixture("percentage_points", answer="159.475708518079")
            oracle = dict(expected_pp=str(expected), ppi_base="1/1", ppi_end="1/1",
                          rows=[], retained_cids=[f"C{n:06d}" for n in range(21, 177)])
            for row, factor in zip(report["eligible"], factors):
                weight = 3 if factor == 32 else 1
                row["base_cost"]["value"] = str(scale * weight)
                row["base_barrel_miles"]["value"] = str(weight)
                row["end_cost"]["value"] = str(scale * factor)
                row["growth"]["value"] = str(factor - 1)
                oracle["rows"].append(dict(cid=row["cid"]["value"], base_cost=f"{scale*weight}/1",
                                           base_barrel_miles=f"{weight}/1", end_cost=f"{scale*factor}/1",
                                           end_barrel_miles="1/1"))
            if scale == 1000:
                report["eligible"].reverse()
                oracle["retained_cids"].reverse()
            result, operands, captured = replay.calculate(report, oracle, Fraction(1, 10**9))
            self.assertEqual(result["statistics"], (Fraction(273, 2), Fraction(273, 2), Fraction(335, 4)))
            self.assertEqual(captured, expected)
            self.assertEqual(operands[20], ("C000021", 31, 3))
            results.append(result)
        self.assertEqual(results[0], results[1])

    def command(self, review, files):
        root = Path(tempfile.mkdtemp(prefix="synthetic-rm26-"))
        command = [sys.executable, "-I", "-B", replay.__file__, "--review", review]
        for role, content in files.items():
            (root / role).write_bytes(content)
            command.extend(["--" + role, root / role])
        return [*command, "--oracle-sha256", sha(files["oracle"])]

    def refused(self, command, text):
        result = subprocess.run(command, shell=False, capture_output=True, timeout=30)
        self.assertEqual((result.returncode, result.stdout), (2, b""), result.stderr)
        self.assertIn(text.encode(), result.stderr)
        self.assertNotIn(b"Traceback", result.stderr)

    def test_both_physical_controls_replay_deterministically_without_qualifying(self):
        for review, (_, sheet, cell, count, _, expected, _, _, display) in SYNTHETIC.items():
            with self.subTest(review=review):
                files = synthetic_review(review)
                command = self.command(review, files)
                first, second = [subprocess.run(command, shell=False, capture_output=True, check=True,
                                                timeout=30).stdout for _ in range(2)]
                self.assertEqual(first, second)
                result = report_json(first)
                self.assertEqual(result["source_sha256"], {k: sha(files[k]) for k in replay.ROLES})
                self.assertEqual(result["answer_cell"], [sheet, cell])
                self.assertEqual((result["eligible_count"], result["retained_count"]), (count, count - 40))
                self.assertEqual(Fraction(result["captured_pp"]), Fraction(expected))
                self.assertLess(abs(Fraction(result["differential_pp"]) - Fraction(expected)), Fraction(1, 10**12))
                self.assertEqual(result["display_pp"], display)
                self.assertEqual(set(result["statistics"].values()), {"31"})
                self.assertEqual(Fraction(result["annualized"]["full_median"]), 1)
                self.assertIs(result["known_answer_qualified"], False)
                self.assertIs(result["saved_answer_checked"], False)
                self.assertEqual(result["ppi_cell_vs_bls"], "unavailable")
                self.refused(command[:-1] + ["b" * 64], "oracle SHA-256 mismatch")
                self.refused(command + ["--anchor", "anc_unpaired"], "together")

    def test_bls_paths_require_the_saved_answer_and_both_years(self):
        command = self.command("final", synthetic_review("final"))
        base, end = ["--bls-base", "base.json"], ["--bls-end", "end.json"]
        saved = ["--answer", "result.json", "--binding", "captures.json", "--anchor", "anc_served"]
        for flags in (base + end, saved + base, saved + end):
            with self.subTest(flags=flags):
                self.refused(command + flags, "supply --bls-base and --bls-end together")

    def test_changed_roles_and_excessive_tolerance_fail_even_after_repinning(self):
        files = synthetic_review("nopr")
        for role in ("mapping", "report", "workbook", "tolerance"):
            changed = dict(files)
            changed[role] = changed[role][:-1]
            self.refused(self.command("nopr", changed), role + " SHA-256")
        oracle = reader.json_object(files["oracle"])
        tolerance = reader.json_object(files["tolerance"])
        files["tolerance"] = reader.encode_report(dict(tolerance, absolute="1/999999999"))
        files["oracle"] = reader.encode_report(dict(oracle, tolerance_sha256=sha(files["tolerance"])))
        self.refused(self.command("nopr", files), "excessive tolerance")

    def test_wrong_cid_weight_endpoint_ppi_formula_or_display_only_match(self):
        files = synthetic_review("final")
        report, oracle = [reader.json_object(files[k]) for k in ("report", "oracle")]
        limit = Fraction(1, 10**9)
        for path, wrong, error in [
            (("rows", 5, "base_barrel_miles"), "2/1", "C000006 base_barrel_miles differs at Inputs!C6"),
            (("rows", 25, "end_cost"), "30/1", "C000026 end_cost differs at Inputs!D26"),
            (("rows", 26, "cid"), "C000001", "duplicate"),
            (("ppi_end",), "32/1", "ppi_end differs"),
            (("retained_cids", 0), "C000001", "retained CID mismatch"),
        ]:
            changed = deepcopy(oracle)
            node = changed
            for key in path[:-1]:
                node = node[key]
            node[path[-1]] = wrong
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, error):
                replay.calculate(report, changed, limit)
        # Agreeing lists cannot promote the wrong cohort.
        both = deepcopy(report)
        both["retained"][0]["value"] = "C000001"
        with self.assertRaisesRegex(ValueError, "computed inclusive cohort"):
            replay.calculate(both, dict(oracle, retained_cids=["C000001"] + oracle["retained_cids"][1:]), limit)
        for role, formula, error in [
                ("quantile_lower", "PERCENTILE.EXC(L1:L195,0.1)", "type-7"),
                ("quantile_lower", "PERCENTILE(L1:L195,0.9)", "probability"),
                ("quantile_upper", "PERCENTILE(L2:L196,0.9)", "range differs"),
                ("quantile_upper", "PERCENTILE('Other'!L1:L195,0.9)", "range differs")]:
            changed = deepcopy(report)
            changed[role]["formula"] = formula
            with self.subTest(formula=formula), self.assertRaisesRegex(ValueError, error):
                replay.calculate(changed, oracle, limit)
        changed = deepcopy(report)
        changed["answer"]["value"] = "-0.0055"
        with self.assertRaisesRegex(ValueError, "answer cell outside"):
            replay.calculate(changed, oracle, limit)
        with self.assertRaisesRegex(ValueError, "scale"):
            replay.decimal_operand("1E+999999")
        with self.assertRaisesRegex(ValueError, "scale"):
            replay.decimal_operand("5e-39")
        self.assertEqual(replay.decimal_operand("5.0e-38"), Fraction(5, 10**38))
        with self.assertRaisesRegex(ValueError, "noncanonical"):
            replay.exact("2/2")

    def test_saved_result_requires_correct_anchor_review_and_false_flags(self):
        # Minimal protocol fields for the envelope validator. No daemon or authority is simulated.
        flags = {key: False for key in replay.FLAGS}
        fields = dict(ka_id="KA-RB-01", oracle="final", accession="20260424-4000", conforms=True,
                      independent_comparison_conforms=True, known_answer_qualified=False,
                      physical_workbook_verified=False, structural_mismatches=[])
        frame = dict(v=1, event="result", verb="ratebase.known_answer", mode="shadow", refusal=None,
                     anchor="anc_served", flags=flags, data=fields)
        self.assertEqual(replay.check_frame(frame, "anc_served", "final"), fields)
        for wrong in [dict(anchor="anc_original"), dict(flags={}), dict(flags=dict(flags, filing_claim=0)),
                      dict(data=dict(fields, known_answer_qualified=True)), dict(v=True), dict(event="refusal")]:
            with self.assertRaises(ValueError):
                replay.check_frame(dict(frame, **wrong), "anc_served", "final")

    def test_saved_row_requires_baseline_weight_and_original_tokens(self):
        report = known_answer_fixture("fraction")
        first = report["eligible"][0]
        row = dict(cid="C000001", growth_exact="30/1", base_weight_exact="1/1", retained=False,
                   cid_cell=dict(raw="C000001", location=dict(sheet="Inputs", cell="A1"), untrusted=True))
        for role, col, value in zip(reader.ENDPOINTS, "BCDE", ("1", "1", "31", "1")):
            row[role] = dict(location=dict(sheet="Inputs", cell=col+"1"), raw=value, exact=value+"/1")
        data = dict(rows=[row], eligible_count=1, retained_count=0, eligible_cids=["C000001"],
                    expected_eligible_cids=["C000001"], retained_cids=[], expected_retained_cids=[])
        args = ({"eligible": [first]}, [("C000001", 30, 1)], set())
        replay.check_rows(data, *args)
        for wrong in [dict(base_weight_exact="2/1"), dict(growth_exact="29/1"), dict(retained=0),
                      dict(base_cost=dict(row["base_cost"], raw="1.0")),
                      dict(end_cost=dict(row["end_cost"], location=dict(sheet="Inputs", cell="B1")))]:
            with self.assertRaisesRegex(ValueError, "C000001"):
                replay.check_rows(dict(data, rows=[dict(row, **wrong)]), *args)

    def test_saved_formula_presentation_and_exclusion_address(self):
        report = known_answer_fixture("fraction")
        address = report["mapping_sha256"]
        excluded = dict(cid=dict(sheet="Inputs", cell="A210", value="C999999"),
                        reason=dict(sheet="Inputs", cell="B210", value="No base-year filing"))
        owner = dict(vintage="synthetic", publication=[1, 2], exclusions=[excluded],
                     barrel_mile_basis=dict(id="synthetic", reference="basis"))

        def located(cell, number=None):
            item = dict(location=dict(sheet=cell["sheet"], cell=cell["cell"]), raw=cell["value"])
            return dict(item, untrusted=True) if number is None else dict(item, exact=number)

        replayed = dict(agrees=True, percentile_cohort_matches=True, missing_retained=[], unexpected_retained=[],
                        answer_unit="fraction", report_blake3="a"*64, answer=located(report["answer"], "1/1"))
        for side, value in (("lower", "61/2"), ("upper", "63/2")):
            cell = report["quantile_" + side]
            replayed[side + "_percentile"] = dict(cohort_matches=True, workbook=located(cell, value),
                                                  formula=located(dict(cell, value="=" + cell["formula"])))
        data = dict(vintage="synthetic", publication_time=[1, 2], base_year=2019, end_year=2024,
                    barrel_mile_basis=dict(id="synthetic", reference="basis", source_address=address),
                    exclusions=[dict(cid=located(excluded["cid"]), reason=located(excluded["reason"]),
                                     source_addresses=[address])],
                    ppi=dict(base=located(report["ppi_base"], "1/1"), end=located(report["ppi_end"], "1/1"),
                             series=located(report["ppi_series"]), growth_exact="0/1"), captured_replay=replayed)
        args = (report, owner, {"report": {"content": "a"*64}})
        replay.check_captures(data, *args)
        for altered in [dict(publication_time=[2, 1]), dict(base_year=2024),
                        dict(barrel_mile_basis=dict(data["barrel_mile_basis"], id="other"))]:
            with self.assertRaises(ValueError):
                replay.check_captures(dict(data, **altered), *args)
        other = deepcopy(data)
        other["exclusions"][0]["reason"]["location"]["cell"] = "B211"
        with self.assertRaisesRegex(ValueError, "exclusion reason"):
            replay.check_captures(other, *args)
        replayed["lower_percentile"]["formula"]["raw"] = report["quantile_lower"]["formula"]
        with self.assertRaisesRegex(ValueError, "percentile formula"):
            replay.check_captures(data, *args)

    def test_saved_binary64_delta_is_exact_and_signed(self):
        target = Fraction("-0.547985307557")
        tolerance = {"id": "synthetic", "absolute": "1/1000000000"}
        comparison = dict(observed_pp=-0.547985307557, expected_pp="-547985307557/1000000000000",
                          signed_residual_pp="-9414817/274877906944000000000000",
                          absolute_error_pp="9414817/274877906944000000000000", within_tolerance=True,
                          observed_display_hundredths=-55, expected_display_hundredths=-55, display_matches=True)
        data = dict(differential_pp=-0.547985307557, published_display_pp="-0.55", numeric_comparison=comparison,
                    tolerance=dict(id="synthetic", absolute_pp="1/1000000000", registry_source="1"*64))
        replay.check_numeric(data, target, target, tolerance, "1"*64)
        comparison["signed_residual_pp"] = "0/1"
        with self.assertRaisesRegex(ValueError, "residual"):
            replay.check_numeric(data, target, target, tolerance, "1"*64)

    def test_original_decision_cannot_move_with_saved_evidence(self):
        cut = dict(anchor="anc_original", sequence=20, at=120)
        binding = dict(cut=cut, workpaper_pin="a"*64, oracle_pin="b"*64)
        pins = {role: sha(role.encode()) for role in replay.ROLES}
        rows = []
        for seq, role in enumerate(replay.ROLES, 1):
            commit = dict(context="CELL-SRC", seq=seq, digest=sha(str(seq).encode()))
            binding[role] = dict(world="synthetic", sha256=pins[role], committed=commit, content="c"*64, root="d"*64)
            rows.append(dict(role=role, sha256=pins[role], blake3="c"*64, cas_root="d"*64,
                             references=[dict(context="CELL-SRC", sequence=seq, digest=commit["digest"])]))
        data = dict(original_cut=cut, source_context="CELL-SRC", workpaper_pin="a"*64, actual_workpaper_pin="a"*64,
                    oracle_pin="b"*64, oracle_sha256=pins["oracle"], source_evidence=rows[::-1])
        replay.check_evidence(data, binding, pins)
        for wrong, error in [(dict(original_cut=dict(cut, anchor="anc_changed")), "decision cut"),
                             (dict(source_evidence=rows[:-1]), "roles"),
                             (dict(actual_workpaper_pin="f"*64), "pin mismatch")]:
            with self.assertRaisesRegex(ValueError, error):
                replay.check_evidence(dict(data, **wrong), binding, pins)
        rows[0]["references"].append(dict(context="CELL-SRC", sequence=21, digest="e"*64))
        with self.assertRaisesRegex(ValueError, "past decision cut"):
            replay.check_evidence(data, binding, pins)


if __name__ == "__main__":
    unittest.main()
