"""Synthetic workbooks and independent expected rows for the offline identity reader."""
import csv
from copy import deepcopy
from hashlib import sha256
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
import unittest
from xml.sax.saxutils import escape
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import read_identity_sources as reader

KEYS = {"opid": "phmsa.files.opid_list", "county": "phmsa.files.npms_county_mileage",
        "eia": "eia.files.ngqs_176"}
URLS = {"opid": "https://www.phmsa.dot.gov/sites/phmsa.dot.gov/files/2026-10/Pipeline%20Operators%20-%20OpIDs.xlsx",
        "county": "https://npms.phmsa.dot.gov/Documents/NPMS_Active_Pipe_County_Mileage.xlsx",
        "eia": "https://www.eia.gov/naturalgas/ngqs/companies.csv"}
COLUMNS = {
    "opid": [["opid", "ID"], ["operator_name", "Operator"], ["status", "Status"], ["flag:gas", "Gas"]],
    "county": [["county_fips", "FIPS"], ["state", "State"], ["opid", "ID"], ["operator_name", "Operator"],
               ["commodity", "Product"], ["miles", "Miles"]],
    "eia": [["eia_company_id", "Company ID"], ["company_name", "Name"], ["state", "State"], ["report_year", "Year"]],
}
ROWS = {
    "opid": [[1, "A & B LLC", "Active", "Y"], [2, "North", "Inactive", "N"], [3, "North", "Active", "Y"]],
    "county": [["38001", "ND", 1, "A & B", "Gas", "12.345"], ["27003", "MN", 1, "A & B", "Gas", "5"],
               ["19001", "IA", 1, "A & B", "Gas", "0"], [1001, "AL", 2, "North", "Oil", "0"]],
    "eia": [[7, "Northern, Inc.", "MN", 2024], [8, "Northern, Inc.", "ND", 2024]],
}


def sha(data):
    return sha256(data).hexdigest()


def workbook(rows, sheet="Records", *, formula=False):
    ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
    rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
    pkg = "http://schemas.openxmlformats.org/package/2006/relationships"
    strings = {}
    def cell(r, c, value):
        address = f"{chr(65 + c)}{r}"
        if formula and r == 2 and c == 0:
            return f'<c r="{address}"><f>1+0</f><v>1</v></c>'
        if isinstance(value, int) or (r > 1 and c == 5):
            return f'<c r="{address}"><v>{value}</v></c>'
        index = strings.setdefault(value, len(strings))
        return f'<c r="{address}" t="s"><v>{index}</v></c>'
    data = io.BytesIO()
    def part(name):
        # Stable raw-object hashes across repeated runs, independent of the wall clock.
        info = zipfile.ZipInfo(name, date_time=(2024, 1, 1, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        return info
    with zipfile.ZipFile(data, "w", compression=zipfile.ZIP_DEFLATED) as z:
        z.writestr(part("_rels/.rels"), f'<Relationships xmlns="{pkg}"><Relationship Id="b" Type="{rel}/officeDocument" Target="xl/book.xml"/></Relationships>')
        z.writestr(part("xl/book.xml"), f'<workbook xmlns="{ns}" xmlns:r="{rel}"><sheets><sheet name="{sheet}" r:id="one"/><sheet name="Unrelated" r:id="two"/></sheets></workbook>')
        z.writestr(part("xl/_rels/book.xml.rels"),
                   f'<Relationships xmlns="{pkg}"><Relationship Id="one" Type="{rel}/worksheet" Target="a.xml"/>'
                   f'<Relationship Id="two" Type="{rel}/worksheet" Target="b.xml"/>'
                   f'<Relationship Id="ss" Type="{rel}/sharedStrings" Target="strings.xml"/></Relationships>')
        z.writestr(part("xl/b.xml"), "Not the authorized sheet")
        with z.open(part("xl/a.xml"), "w") as out:
            out.write(f'<worksheet xmlns="{ns}"><sheetData>'.encode())
            for r, row in enumerate(rows, 1):
                cells = "".join(cell(r, i, v) for i, v in enumerate(row))
                out.write(f'<row r="{r}">{cells}</row>'.encode())
            out.write(b'</sheetData></worksheet>')
        shared = "".join(f"<si><t>{escape(s)}</t></si>" for s in strings)
        z.writestr(part("xl/strings.xml"), f'<sst xmlns="{ns}">{shared}</sst>')
    return data.getvalue()


def source_bytes(role, rows, *, xlsx=False):
    table = [[h for _, h in COLUMNS[role]], *rows]
    if role != "eia" or xlsx:
        return workbook(table)
    buf = io.StringIO()
    csv.writer(buf).writerows(table)
    return buf.getvalue().encode("utf-8-sig")


def setup_sources(rows=ROWS, *, terms_pin=None):
    blobs, sources, registry = {}, {}, []
    for n, role in enumerate(KEYS, 1):
        data = source_bytes(role, rows[role])
        blobs[role] = data
        terms = terms_pin or sha(f"terms-{role}".encode())
        method = "manual_import" if role == "opid" else "public_download"
        registry.append(f'''[[sources]]
source_key = "{KEYS[role]}"
parser_ids = ["fpline.identity-sources"]
access = "public_keyless"
access_terms = "terms-{role}"
url_template = "{URLS[role]}"
[[access_terms]]
id = "terms-{role}"
artifact_scope = "{KEYS[role].replace('.', '/')}"
terms_sha256 = "{terms}"
licence_class = "L0"
access_method = "{method}"
automated_access = "{"prohibited" if role == "opid" else "permitted"}"
key_requirement = "none"
valid = true
''')
        item = {"raw": {"source_key": KEYS[role], "locator": URLS[role], "raw_sha256": sha(data),
                        "bytes": len(data), "cas_root": sha(b"synthetic-cas" + data),
                        "retrieved_at_unix": 100, "cell_src_seq": n},
                "terms_sha256": terms, "release": f"synthetic-{role}", "receipt_id": f"rcpt_synthetic_{n}",
                "classification": "public", "acquisition": "manual" if role == "opid" else "harvester",
                "available_at": 110, "valid": {"start": 20 if role == "county" else 10, "end": 200},
                "table": "Records", "header_row": 1, "format": "csv" if role == "eia" else "xlsx",
                "columns": deepcopy(COLUMNS[role])}
        sources[role] = item
    sources["opid"].update(who_role="curator", how="synthetic manual control")
    sources["eia"].update(scope="eia176_company_only", valid={"start": 1672531200, "end": 1735689600})
    blobs["registry"] = "\n".join(registry).encode()
    manifest = {"schema": "fpline.identity-sources/1", "sources": sources, "curator": "curator",
                "registry_sha256": sha(blobs["registry"]), "vintage": "synthetic-2026"}
    review = {"schema": "fpline.identity-review/1", "approved": True, "reviewer": "reviewer",
              "reviewed_at": 120, "manifest_terms_sha256": sha(b"manifest terms"),
              "review_terms_sha256": sha(b"review terms")}
    return blobs, manifest, review


def write_inputs(path, blobs, manifest, review):
    # Pins in these disposable test inputs are independent of the extractor.
    manifest_bytes = json.dumps(manifest).encode()
    review_bytes = json.dumps(dict(review, manifest_sha256=sha(manifest_bytes))).encode()
    files = dict(blobs, manifest=manifest_bytes, review=review_bytes)
    argv = [sys.executable, "-I", "-B", reader.__file__, "--review-sha256", sha(review_bytes)]
    for role, data in files.items():
        file = path / role
        file.write_bytes(data)
        argv.extend(["--" + role, str(file)])
    return argv


class IdentitySources(unittest.TestCase):
    def setUp(self):
        self.blobs, self.manifest, self.review = setup_sources()
        self.sources = self.manifest["sources"]
        self.tmp = Path(tempfile.mkdtemp(prefix="fpl_identity_"))

    def invoke(self, *extra, refusal=None, cut=120, sequence=3, alter=None):
        argv = write_inputs(self.tmp, self.blobs, self.manifest, self.review)
        if alter:
            alter(self.tmp)
        if cut is not None:
            argv += ["--cut", str(cut)]
        result = subprocess.run([*argv, "--sequence", str(sequence), *extra], capture_output=True, timeout=20)
        if refusal is not None:
            self.assertEqual((1, b""), (result.returncode, result.stdout), result.stderr)
            self.assertTrue(result.stderr.startswith(f"FPLINE-REF-{refusal}:".encode()), result.stderr)
            self.assertNotIn(b"Traceback", result.stderr)
            return
        self.assertEqual(result.returncode, 0, result.stderr)
        try:
            return json.loads(result.stdout)
        except (UnicodeError, json.JSONDecodeError) as error:
            self.fail(f"expected a UTF-8 JSON response for {extra}: {error}")

    def replace(self, role, data):
        self.blobs[role] = data
        self.sources[role]["raw"].update(bytes=len(data), raw_sha256=sha(data), cas_root=sha(b"synthetic-cas" + data))

    def test_opid_row_roundtrip(self):
        report = self.invoke()
        table = report["tables"]["opid"]
        self.assertEqual(len(table["rows"]), 3)
        self.assertEqual(table["rows"][0]["values"], {
            "opid": 1, "status": "Active", "operator_name": "A & B LLC", "system_type_flags": {"gas": "Y"}})
        self.assertEqual(table["columns"]["operator_name"], "B")
        self.assertEqual(table["rows"][0]["row"], 2)
        self.assertEqual(table["rows"][0]["raw"]["opid"], "1")
        self.assertEqual(table["source"]["raw"]["raw_sha256"], sha(self.blobs["opid"]))
        self.assertEqual(table["parser"], {"parser": "fpline.identity-sources", "parser_version": "1"})

    def test_county_miles_exact_and_state_set_derivation(self):
        report = self.invoke()
        rows = report["tables"]["county"]["rows"]
        self.assertEqual(rows[0]["raw"]["miles"], "12.345")
        self.assertEqual((rows[0]["values"]["miles"], rows[0]["values"]["unit"]), ("2469/200", "mile"))
        self.assertEqual(rows[-1]["values"]["county_fips"], "01001")
        self.assertEqual(report["geography"]["1"], {"states": ["MN", "ND"], "counties": ["27003", "38001"],
                                                    "miles": "3469/200", "source_rows": [2, 3, 4]})
        self.assertEqual(report["geography"]["2"]["states"], [])
        self.assertNotIn("3", report["geography"])
        moved = deepcopy(ROWS["county"][::-1])
        moved[-1][-1] = "12.345000"
        self.replace("county", source_bytes("county", moved))
        changed = self.invoke()
        for key in ("miles", "states", "counties"):
            self.assertEqual(changed["geography"]["1"][key], report["geography"]["1"][key])
        self.assertNotEqual(changed["manifest"], report["manifest"])

    def test_eia176_company_ids_and_sheet_isolation(self):
        csv_result = self.invoke()["tables"]["eia"]
        self.assertEqual(csv_result["columns"]["company_name"], "Name")
        self.sources["eia"]["format"] = "xlsx"
        self.replace("eia", source_bytes("eia", ROWS["eia"], xlsx=True))
        sheet = self.invoke()["tables"]["eia"]
        self.assertEqual(sheet["rows"], csv_result["rows"])
        self.assertEqual([(r["values"]["company_name"], r["values"]["state"], r["values"]["eia_company_id"])
                          for r in sheet["rows"]], [("Northern, Inc.", "MN", 7), ("Northern, Inc.", "ND", 8)])
        self.sources["eia"]["table"] = "Unrelated"
        self.invoke(refusal=242)

    def test_dated_folder_move_does_not_change_schema(self):
        before = self.invoke()
        raw = self.sources["opid"]["raw"]
        raw["locator"] = raw["locator"].replace("2026-10", "2026-11")
        self.invoke(refusal=240)
        self.blobs["registry"] = self.blobs["registry"].replace(b"2026-10", b"2026-11")
        self.manifest["registry_sha256"] = sha(self.blobs["registry"])
        after = self.invoke()
        self.assertEqual(before["tables"]["opid"]["schema_sha256"], after["tables"]["opid"]["schema_sha256"])
        self.assertNotEqual(before["manifest"]["source"], after["manifest"]["source"])

    def test_manual_card_pins_one_workbook_in_one_folder(self):
        filename = b"Pipeline%20Operators%20-%20OpIDs.xlsx"
        self.blobs["registry"] = self.blobs["registry"].replace(filename, b"")
        self.manifest["registry_sha256"] = sha(self.blobs["registry"])
        self.assertEqual(self.invoke("--evidence", "opid:2:opid")["url"], URLS["opid"])
        raw = self.sources["opid"]["raw"]
        raw["locator"] = URLS["opid"].replace("2026-10", "2026-11")
        self.invoke(refusal=240)
        raw["locator"] = URLS["opid"].replace("OpIDs", "Other")
        self.invoke(refusal=246)

    def test_live_catalog_is_discoverable_but_pending_terms_block_the_three_sources(self):
        registry = (reader.ROOT / "registries/sources.toml").read_bytes()
        catalog = tomllib.loads(registry.decode())
        cards = {row["source_key"]: row for row in catalog["sources"]}
        terms = {row["id"]: row for row in catalog["access_terms"]}
        notice = (reader.ROOT / "data/fixtures/bd-049/pending_live_terms_notice.txt").read_bytes()
        self.assertEqual({key for key, row in cards.items() if "gate.net.xwalk.01" in row["feeds"]},
                         set(KEYS.values()) | {"phmsa.files"})
        self.assertEqual({key for key, row in cards.items() if "crosswalk.identity" in row["feeds"]},
                         set(KEYS.values()))
        for role, key in KEYS.items():
            card = cards[key]
            rule = terms[card["access_terms"]]
            self.assertEqual(rule["artifact_scope"], key.replace(".", "/"))
            self.assertIn(reader.PARSER, card["parser_ids"])
            self.assertEqual((rule["valid"], rule["grants"]), (False, []))
            self.assertEqual(rule["terms_sha256"], sha(notice))
            self.assertEqual(rule["robots"]["sha256"], sha(notice))
            self.assertEqual(rule["access_method"], "manual_import" if role == "opid" else "public_download")
            with self.assertRaises(reader.Refused) as caught:
                reader.check_source(role, self.sources[role], catalog, self.review, 3)
            self.assertEqual(caught.exception.code, 340)
        self.blobs["registry"] = registry
        self.manifest["registry_sha256"] = sha(registry)
        self.invoke(refusal=340)

    def test_sibling_terms_cannot_be_swapped_even_if_the_receipts_match(self):
        original = self.blobs["registry"]
        county = b'access_terms = "terms-county"'
        eia = b'access_terms = "terms-eia"'
        for field in (county, eia):
            self.assertEqual(original.count(field), 1)
        self.blobs["registry"] = original.replace(county, b"SWAP").replace(eia, county).replace(b"SWAP", eia)
        self.manifest["registry_sha256"] = sha(self.blobs["registry"])
        for role, sibling in [("county", "eia"), ("eia", "county")]:
            self.sources[role]["terms_sha256"] = sha(f"terms-{sibling}".encode())
        self.invoke("--manifest-only", refusal=340)

    def test_matching_receipts_cannot_validate_a_pending_policy_document(self):
        notice = (reader.ROOT / "data/fixtures/bd-049/pending_live_terms_notice.txt").read_bytes()
        self.assertEqual(sha(notice), reader.PENDING_NOTICE_SHA256)
        for role in KEYS:
            for field in ("terms", "licence", "robots"):
                with self.subTest(role=role, field=field):
                    blobs, manifest, review = setup_sources()
                    terms = manifest["sources"][role]
                    old = f'terms_sha256 = "{terms["terms_sha256"]}"'
                    if field == "terms":
                        terms["terms_sha256"] = sha(notice)
                        new = f'terms_sha256 = "{sha(notice)}"'
                    elif field == "licence":
                        new = old + f'\nlicence_sha256 = "{sha(notice)}"'
                    else:
                        new = old + f'\nrobots = {{ sha256 = "{sha(notice)}" }}'
                    self.assertEqual(blobs["registry"].count(old.encode()), 1)
                    blobs["registry"] = blobs["registry"].replace(old.encode(), new.encode())
                    manifest["registry_sha256"] = sha(blobs["registry"])
                    self.blobs, self.manifest, self.review = blobs, manifest, review
                    self.invoke("--manifest-only", refusal=340)

    def test_company_index_is_never_the_reviewed_release(self):
        index = "https://www.eia.gov/naturalgas/ngqs/"
        self.blobs["registry"] = self.blobs["registry"].replace(URLS["eia"].encode(), index.encode())
        self.manifest["registry_sha256"] = sha(self.blobs["registry"])
        self.invoke(refusal=240)
        self.sources["eia"]["raw"]["locator"] = index
        self.invoke(refusal=343)

    def test_manifest_and_source_locators(self):
        pins = self.invoke("--manifest-only")
        self.assertEqual([pins[k] for k in ("opid_sha256", "county_mileage_sha256", "eia176_company_sha256")],
                         [sha(self.blobs[k]) for k in ("opid", "county", "eia")])
        for role, field, coord, grain in [
            ("opid", "opid", "A", "phmsa_opid"), ("county", "miles", "F", "npms_county_mileage"),
            ("eia", "eia_company_id", "Company ID", "eia176_company"),
        ]:
            ev = self.invoke("--evidence", f"{role}:2:{field}")
            self.assertEqual((ev["table"], ev["row"], ev["column"], ev["grain"]), ("Records", "2", coord, grain))
            self.assertEqual(ev["manifest"], pins)
            self.assertNotIn("issuer_assertion", ev)
            self.assertEqual({r["source"] for r in ev["admission_restrictions"]["rights"]},
                             {ev["raw_sha256"], ev["content_digest"], ev["schema_sha256"]})
        self.invoke("--evidence", "eia:7:company_name", refusal=246)

    def test_empty_selectors_cannot_fall_back_to_full_table_output(self):
        for option in ("--evidence", "--candidates", "--verify"):
            with self.subTest(option=option):
                self.invoke(option, "", refusal=246)

    def test_eia_annual_comparisons_are_row_specific(self):
        self.replace("eia", source_bytes("eia", [*ROWS["eia"], [7, "Northern, Inc.", "MN", 2023]]))
        request = comparison([])
        request.update(eia_rows=[4, 3, 2])
        request["query"]["valid"] = {"start": 1704067200, "end": 1735689600}
        path = self.tmp / "companies"
        path.write_bytes(json.dumps(request).encode())
        records = self.invoke("--candidates", path)["universe"]
        self.assertEqual([r["id"] for r in records], ["eia176-7-row-2", "eia176-8-row-3", "eia176-7-row-4"])
        self.assertEqual(len({r["source"] for r in records}), 3)
        for profile in records:
            self.assertEqual(profile["states"], {"unavailable": "no-mileage-footprint"})
            self.assertEqual(profile["name"], {"available": "Northern, Inc."})
        ev = self.invoke("--evidence", "eia:4:eia_company_id")
        self.assertEqual(records[2]["valid"], {"start": 1672531200, "end": 1704067200})
        self.assertEqual(ev["valid"], records[2]["valid"])
        self.assertEqual(records[0]["valid"], request["query"]["valid"])
        self.sources["eia"]["valid"] = request["query"]["valid"]
        self.invoke(refusal=208)

    def test_candidate_inputs_must_bind_the_policy_and_query(self):
        path = self.tmp / "query"
        for update, code in [({"query": {}}, 242), ({"policy": {}}, 242),
                             ({"eia_rows": [2, 2]}, 242), ({"eia_rows": [10]}, 246)]:
            path.write_bytes(json.dumps(dict(comparison([1]), **update)).encode())
            self.invoke("--candidates", path, refusal=code)
        request = comparison([1])
        request["query"]["source"] = "0" * 64
        path.write_bytes(json.dumps(request).encode())
        self.invoke("--candidates", path, refusal=246)

    def test_candidate_geography_is_scoped_and_missing_is_not_disagreement(self):
        path = self.tmp / "query"
        request = comparison([3, 2, 1])
        path.write_bytes(json.dumps(request).encode())
        candidates = self.invoke("--candidates", path)
        self.assertEqual(candidates["query"], request["query"])
        self.assertEqual(candidates["policy"], request["policy"])
        first, second, third = candidates["universe"]
        self.assertEqual(first["states"], {"available": {"scheme": "usps", "members": ["MN", "ND"]}})
        self.assertEqual(first["counties"]["available"]["members"], ["27003", "38001"])
        self.assertEqual(first["name"], {"available": "A & B LLC"})
        self.assertEqual(first["valid"], {"start": 20, "end": 200})
        self.assertEqual(second["states"], {"unavailable": "no-positive-mileage"})
        self.assertEqual(third["states"], {"unavailable": "no-county-observation"})
        self.assertEqual(third["valid"], {"start": 10, "end": 200})
        for ids, code in [([], 242), ([1, 1], 242), ([True], 242), ([9999], 246)]:
            path.write_bytes(json.dumps(comparison(ids)).encode())
            self.invoke("--candidates", path, refusal=code)
        path.write_bytes(json.dumps(comparison([1])).encode())
        self.sources["county"]["valid"] = {"start": 200, "end": 300}
        self.invoke("--candidates", path, refusal=208)

    def test_verify_reparses_each_value_and_locator(self):
        report = self.invoke()
        path = self.tmp / "saved"
        path.write_bytes(reader.encode(report))
        summary = self.invoke("--verify", path)
        self.assertEqual(summary["row_counts"], {"opid": 3, "county": 4, "eia": 2})
        self.assertTrue(summary["reparse_verified"])
        self.assertEqual(summary["report_sha256"], sha(path.read_bytes()))
        for field, bad in [("row", 999), ("raw", {}), ("values", {})]:
            changed = deepcopy(report)
            changed["tables"]["eia"]["rows"][0][field] = bad
            path.write_bytes(reader.encode(changed))
            self.invoke("--verify", path, refusal=247)

    def test_unreviewed_edits_and_broken_chain(self):
        for part in ("review", "manifest", "registry", "opid", "county", "eia"):
            def edit(path):
                f = path / part
                f.write_bytes(f.read_bytes() + b" ")
            self.invoke(alter=edit, refusal=246)
        self.sources["eia"]["raw"]["cas_root"] = "0" * 64
        self.invoke(refusal=246)

    def test_cut_and_new_vintage(self):
        old = self.invoke()
        self.invoke(cut=None, refusal=221)
        self.invoke(cut=119, refusal=208)
        self.invoke(sequence=2, refusal=208)
        self.review["reviewed_at"] = 150
        self.sources["eia"]["release"] = "new-vintage"
        self.sources["eia"]["available_at"] = 148
        self.sources["eia"]["raw"]["cell_src_seq"] = 4
        self.invoke(cut=150, sequence=3, refusal=208)
        self.invoke(cut=120, sequence=4, refusal=208)
        later = self.invoke(cut=150, sequence=4)
        self.assertNotEqual(later["manifest"]["source"], old["manifest"]["source"])
        self.assertEqual(old["tables"]["eia"]["source"]["release"], "synthetic-eia")

    def test_registry_refusals(self):
        original = self.blobs["registry"]
        # The OPID file is manually acquired. The first permitted automated
        # download is the county workbook, whose permission this case revokes.
        self.assertEqual(self.invoke("--summary")["row_counts"]["opid"], 3)
        for old, new, code in [(b"phmsa.files.opid_list", b"wrong-key", 240),
                               (b'parser_ids = ["fpline.identity-sources"]', b'parser_ids = []', 240),
                               (b'parser_ids = ["fpline.identity-sources"]', b'parser_ids = "fpline.identity-sources"', 240),
                               (b'artifact_scope = "phmsa/files/opid_list"', b'', 340),
                               (b"valid = true", b"valid = false", 340),
                               (b'"permitted"', b'"prohibited"', 340),
                               (b'"none"', b'"required"', 342),
                               (b'"L0"', b'"L4"', 343)]:
            self.blobs["registry"] = original.replace(old, new, 1)
            self.manifest["registry_sha256"] = sha(self.blobs["registry"])
            self.invoke(refusal=code)

    def test_reject_role_substitution_and_restricted_sources(self):
        for role, key, value, code in [
            ("opid", "acquisition", "harvester", 342), ("opid", "who_role", "", 246),
            ("county", "classification", "PIMMA", 343), ("county", "classification", "CUI", 343),
            ("eia", "scope", "full_ngqs", 343), ("eia", "scope", "eia191", 343),
            ("eia", "terms_sha256", sha(b"other terms"), 340),
        ]:
            before = self.sources[role][key]
            self.sources[role][key] = value
            self.invoke(refusal=code)
            self.sources[role][key] = before
        self.sources["eia"]["raw"], self.sources["opid"]["raw"] = self.sources["opid"]["raw"], self.sources["eia"]["raw"]
        self.invoke(refusal=246)

    def test_non_author_review(self):
        self.review["reviewer"] = "Curator"
        self.invoke(refusal=246)
        self.review.update(reviewer="different", approved=False)
        self.invoke(refusal=246)

    def test_cross_source_receipts_and_mismatched_release(self):
        self.sources["county"]["receipt_id"] = self.sources["opid"]["receipt_id"]
        self.invoke(refusal=246)
        self.sources["county"]["receipt_id"] = "different-receipt"
        self.sources["eia"]["raw"]["locator"] = URLS["eia"].replace("companies.csv", "other.csv")
        self.invoke(refusal=240)

    def test_inconsistent_state_fips_quarantines_full_release(self):
        for code, state in [("38001", "MN"), ("27003", "ND")]:
            rows = deepcopy(ROWS["county"])
            rows.append([code, state, 3, "North", "Oil", "1.50"])
            self.replace("county", source_bytes("county", rows))
            self.invoke(refusal=242)

    def test_damaged_tables_refuse_without_partial_output(self):
        for role in ("opid", "county"):
            before = self.blobs[role]
            for bad in [before[:40], workbook(ROWS[role]), workbook([["renamed"], *ROWS[role]]),
                        workbook([[h for _, h in COLUMNS[role]], *ROWS[role]], formula=True)]:
                self.replace(role, bad)
                self.invoke(refusal=242)
            self.replace(role, before)
        before = self.blobs["eia"]
        for bad in [before + b'9,"unfinished', before.replace(b"Year", b"StorageCapacity"),
                    before.replace(b"Year", b"Year,EIA191"), before + b"1,X,IL,2023,added"]:
            self.replace("eia", bad)
            self.invoke(refusal=242)

    def test_invalid_values_quarantine_the_table(self):
        for role, i, value in [("county", 5, "-1"), ("county", 5, "1e999"), ("county", 5, "NaN"),
                               ("county", 0, "00000"), ("opid", 0, 100000), ("opid", 0, 2),
                               ("eia", 0, 0), ("eia", 3, "unknown")]:
            rows = deepcopy(ROWS[role])
            rows[0][i] = value
            self.replace(role, source_bytes(role, rows))
            self.invoke(refusal=242)
            self.replace(role, source_bytes(role, ROWS[role]))


def comparison(opids):
    return {"opids": opids,
            "query": {"id": "ferc-cid-C000101", "valid": {"start": 10, "end": 200},
                      "source": sha(b"synthetic state comparison"),
                      "name": {"available": "A & B LLC"}, "commodity": {"unavailable": "not-filed"},
                      "states": {"available": {"scheme": "usps", "members": ["ND", "MN", "IA"]}},
                      "counties": {"unavailable": "not-filed"}, "coordinates": {"unavailable": "not-filed"}},
            "policy": {"id": "synthetic", "source": sha(b"comparison policy"),
                       "state_threshold": "1/2", "county_threshold": "1/2",
                       "coordinate_reference": "wgs84-deg", "lat_tol_microdegrees": 5000,
                       "lon_tol_microdegrees": 5000}}


if __name__ == "__main__":
    unittest.main()
