"""Extract or verify a reviewed RM26-6 cell map against one admitted local XLSX.

Offline capture-side tooling. The supplied receipt and mapping SHA-256 must
come from independent custody. This extracts evidence; it grants no source
rights, evaluates no workbook formulas, and issues no known-answer verdict.
"""
import argparse
import hashlib
import io
import json
import posixpath
import re
import sys
import xml.etree.ElementTree as ET
import zipfile
import zlib
from pathlib import Path

SHEET = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
PKG = "{http://schemas.openxmlformats.org/package/2006/relationships}"
REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
MAX_XML = 32 * 1024 * 1024
MAX_TOTAL = 128 * 1024 * 1024
MAX_MAP = 4 * 1024 * 1024
MAX_REPORT = 1024 * 1024  # fpline_formats::json::MAX_BYTES
PROFILES = {
    "20251120-3018": ("2025 Five Year Index Review Workpapers (File)_1.0 (1).xlsx",
                      1_108_256, ("Exhibit 1", "C11"), 196, 156),
    "20260424-4000": ("Attachment A.xlsx", 3_434_276, ("Exh1", "D12"), 195, 155),
}
ENDPOINTS = ("base_cost", "base_barrel_miles", "end_cost", "end_barrel_miles")
XSTRING_ESCAPE = re.compile(r"_x([0-9A-Fa-f]{4})_")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate JSON field")
        result[key] = value
    return result


def json_object(data):
    def reject_constant(_):
        raise ValueError("invalid JSON number")

    try:
        value = json.loads(data, object_pairs_hook=unique_fields, parse_constant=reject_constant)
    except json.JSONDecodeError as error:
        raise ValueError(f"invalid JSON at line {error.lineno}, column {error.colno}") from error
    require(isinstance(value, dict), "expected JSON object")
    return value


def read_bounded(path, size):
    with Path(path).open("rb") as source:
        data = source.read(size + 1)
    require(len(data) <= size, "input exceeds size bound")
    return data


def pinned_bytes(path, size, expected, role):
    data = read_bounded(path, size)
    require(hashlib.sha256(data).hexdigest() == expected, role + " SHA-256 mismatch")
    return data


def listing_files(listing, receipt):
    """Rows of a saved file list in a common shape, from either form a capture can save.

    The live `/eLibraryWebAPI/api/File/GetFileListFromP8/{accession}` body is `{"DataList": [...], "ErrorList": ...}`
    with rows keyed `ID`, `Orig_File_Name`, `File_Size_Num`, `Availability_Mode` and `Accession_Number`; it carries
    no docket (each row's `Docket_List` is empty for both RM26-6 accessions), so scope comes from every row's
    accession, the receipt's RM26-6-000 docket and the pinned PROFILES. The normalized form names `accession`,
    `docket` and `files` rows keyed `fileId`, `fileName`, `fileSizeBytes` and `availability`.
    """
    if "DataList" in listing:
        require(not listing.get("ErrorList"), "file list reports errors")
        rows = listing["DataList"]
        require(isinstance(rows, list) and all(isinstance(row, dict) for row in rows), "invalid file list")
        require(receipt["docket"] == "RM26-6-000" and
                all(row.get("Accession_Number") == receipt["accession"] for row in rows), "file list scope mismatch")
        return [dict(fileId=row.get("ID"), fileName=row.get("Orig_File_Name"), fileSizeBytes=row.get("File_Size_Num"),
                     availability=row.get("Availability_Mode")) for row in rows]
    require(listing.get("accession") == receipt["accession"] and
            listing.get("docket") == receipt["docket"] == "RM26-6-000", "file list scope mismatch")
    files = listing.get("files")
    require(isinstance(files, list) and all(isinstance(row, dict) for row in files), "invalid file list")
    return files


def check_listing(data, receipt):
    """Bind the supplied acquisition receipt to one exact entry in a saved file list."""
    listing = json_object(data)
    require("_fixture_notice" not in listing, "fixture file list cannot establish attachment identity")
    name, size, *_ = PROFILES[receipt["accession"]]
    files = listing_files(listing, receipt)
    candidates = [row for row in files if row.get("fileName") == name]
    require(len(candidates) == 1, "missing or ambiguous named attachment")
    row = candidates[0]
    require(row.get("availability") == "P", "attachment is not public")
    require(type(row.get("fileSizeBytes")) is int and row["fileSizeBytes"] == size,
            "listed workbook size mismatch")
    file_id = row.get("fileId")
    require(isinstance(file_id, str) and file_id.strip() and file_id == receipt.get("file_id")
            and sum(f.get("fileId") == file_id for f in files) == 1,
            "missing, mismatched or ambiguous attachment ID")


def coordinate(value):
    require(isinstance(value, list) and len(value) == 2, "expected [sheet, A1]")
    sheet, a1 = value
    require(isinstance(sheet, str) and 0 < len(sheet) <= 255 and isinstance(a1, str),
            "invalid sheet or coordinate")
    match = re.fullmatch(r"([A-Z]{1,3})([1-9][0-9]{0,6})", a1)
    require(match and int(match[2]) <= 1_048_576, "invalid A1 coordinate")
    column = 0
    for c in match[1]:
        column = column * 26 + ord(c) - ord("A") + 1
    require(column <= 16_384, "invalid A1 column")
    return sheet, a1


def part_xml(archive, path, expected):
    data = archive.read(path)
    # The two-workpaper profile accepts UTF-8 SpreadsheetML only.
    text = data.decode("utf-8-sig")
    require("\x00" not in text and "<!DOCTYPE" not in text, "unsupported XML declaration")
    root = ET.fromstring(text)
    require(root.tag == expected, "unexpected XML part " + path)
    return root


def relationships(archive, source, kinds):
    folder, filename = posixpath.split(source)
    path = posixpath.join(folder, "_rels", filename + ".rels")
    root = part_xml(archive, path, PKG + "Relationships")
    rows = {}
    ids = set()
    for node in root.findall(PKG + "Relationship"):
        rid = node.attrib["Id"]
        require(rid and rid not in ids, "duplicate relationship id")
        ids.add(rid)
        kind = node.attrib["Type"]
        if kind not in {REL + "/" + k for k in kinds}:
            continue
        target = node.attrib["Target"]
        require(node.get("TargetMode", "Internal") == "Internal" and target and
                not any(c in target for c in ("\\", ":", "?", "#", "%")) and
                not target.startswith("//"), "unsupported relationship target")
        absolute = target.startswith("/")
        part = posixpath.normpath(target[1:] if absolute else posixpath.join(folder, target))
        require(part not in (".", "..") and not part.startswith("../"), "invalid package target")
        rows[rid] = (kind.rsplit("/", 1)[-1], part)
    return rows


def decode_xstring(value):
    # ST_Xstring stores UTF-16 code units as _xHHHH_. Replace matches in
    # the original text once: _x005F_x0041_ means the literal _x0041_, not A.
    decoded = XSTRING_ESCAPE.sub(lambda match: chr(int(match[1], 16)), value)
    try:
        # Combine encoded surrogate pairs without accepting isolated halves
        # or changing ordinary non-BMP characters already decoded from XML.
        return decoded.encode("utf-16-le", "surrogatepass").decode("utf-16-le")
    except UnicodeDecodeError as error:
        raise ValueError("unpaired UTF-16 surrogate in string cell") from error


def string_value(node):
    # Only direct text/rich-text runs participate. Phonetic annotations do not.
    plain = node.findall(SHEET + "t")
    runs = node.findall(SHEET + "r")
    require(len(plain) <= 1 and not (plain and runs), "ambiguous string cell")
    tokens = plain if plain else [r.find(SHEET + "t") for r in runs]
    require(all(t is not None for t in tokens), "string run lacks text")
    # Each text element is its own Xstring. Joining rich-text runs first
    # could invent an escape sequence spanning two independently stored runs.
    return "".join(decode_xstring(t.text or "") for t in tokens)


def cell_data(node, strings):
    values = node.findall(SHEET + "v")
    formulas = node.findall(SHEET + "f")
    require(len(values) <= 1 and len(formulas) <= 1, "duplicate cell value/formula")
    token = values[0].text if values else None
    kind = node.get("t", "n")
    result = {}
    if kind == "s":
        require(token and re.fullmatch(r"[0-9]{1,9}", token) and int(token) < len(strings),
                "invalid shared string index")
        result.update(kind="text", value=strings[int(token)], shared_index=token)
    elif kind == "inlineStr":
        inline = node.findall(SHEET + "is")
        require(len(inline) == 1 and token is None, "invalid inline string")
        result.update(kind="text", value=string_value(inline[0]))
    elif kind == "str":
        require(isinstance(token, str), "empty string cache")
        result.update(kind="text", value=decode_xstring(token))
    elif kind == "n":
        require(isinstance(token, str) and len(token) <= 128 and
                re.fullmatch(r"[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?", token),
                "missing or invalid numeric cache")
        result.update(kind="number", value=token)
    else:
        raise ValueError("unsupported mapped cell type " + kind)
    if formulas:
        formula = formulas[0]
        # Shared-formula followers have no local expression. Their cached
        # numeric values may be observed, but cannot supply a quantile formula.
        result["formula_type"] = formula.get("t", "normal")
        result["formula"] = formula.text
    return result


def read_worksheets(blob, names):
    """Resolve only the named worksheets, preserving the workbook's string table."""
    with zipfile.ZipFile(io.BytesIO(blob)) as archive:
        members = archive.infolist()
        require(len(members) <= 4096 and len({p.filename for p in members}) == len(members),
                "too many or duplicate package parts")
        require(sum(p.file_size for p in members) <= MAX_TOTAL and all(
            p.file_size <= MAX_XML and not p.flag_bits & 1 for p in members),
            "encrypted or oversized workbook")
        book_parts = relationships(archive, "", {"officeDocument"})
        require(len(book_parts) == 1, "expected one workbook")
        _, book_path = next(iter(book_parts.values()))
        book = part_xml(archive, book_path, SHEET + "workbook")
        parts = relationships(archive, book_path, {"worksheet", "sharedStrings"})
        sst = [path for kind, path in parts.values() if kind == "sharedStrings"]
        require(len(sst) <= 1, "ambiguous shared string table")
        strings = ([string_value(s) for s in part_xml(archive, sst[0], SHEET + "sst").findall(SHEET + "si")]
                   if sst else [])
        sheets = {}
        for entry in book.findall(SHEET + "sheets/" + SHEET + "sheet"):
            name = entry.attrib["name"]
            require(name not in sheets, "duplicate sheet name")
            sheets[name] = entry.attrib["{" + REL + "}id"]
        selected_parts = set()
        for sheet in names:
            require(sheet in sheets and sheets[sheet] in parts, "missing mapped worksheet " + sheet)
            kind, path = parts[sheets[sheet]]
            require(kind == "worksheet" and path not in selected_parts, "ambiguous worksheet part")
            selected_parts.add(path)
            yield sheet, part_xml(archive, path, SHEET + "worksheet"), strings


def read_cells(blob, requested):
    wanted = {}
    for sheet, a1 in requested:
        wanted.setdefault(sheet, set()).add(a1)
    result = {}
    for sheet, table, strings in read_worksheets(blob, wanted):
        addresses = wanted[sheet]
        for row in table.findall(SHEET + "sheetData/" + SHEET + "row"):
            for cell in row.findall(SHEET + "c"):
                a1 = cell.get("r")
                if a1 in addresses:
                    key = (sheet, a1)
                    require(key not in result, "duplicate worksheet cell")
                    if "r" in row.attrib:
                        require(row.attrib["r"] == re.search(r"[0-9]+$", a1)[0],
                                "cell address disagrees with row")
                    result[key] = cell_data(cell, strings)
        require(all((sheet, a1) in result for a1 in addresses), "missing required worksheet cell")
    return result


def review_population(mapping):
    """Resolve exclusion citations separately from the eligible calculation inputs."""
    owner = mapping.get("admission")
    require(isinstance(owner, dict), "physical review requires an admission and declared CID population")
    declared, exclusions = owner["declared_cids"], owner["exclusions"]
    require(isinstance(declared, list) and 0 < len(declared) <= 4096
            and all(isinstance(c, str) and re.fullmatch(r"C[0-9]{6}", c) for c in declared)
            and len(set(declared)) == len(declared), "invalid or duplicate declared CID")
    require(isinstance(exclusions, list) and len(exclusions) + len(mapping["eligible"]) == len(declared),
            "declared cohort does not cover eligible and excluded CIDs")
    cited = {}
    for row in exclusions:
        require(isinstance(row, dict) and set(row) == {"cid", "reason"}, "invalid exclusion")
        for role in ("cid", "reason"):
            entry = row[role]
            require(isinstance(entry, dict) and set(entry) == {"sheet", "cell", "value"},
                    "missing exclusion locator")
            addr = coordinate([entry["sheet"], entry["cell"]])
            value = entry["value"]
            require(isinstance(value, str) and value.strip() and len(value.encode()) <= 4096,
                    "empty or excessive exclusion token")
            require(cited.setdefault(addr, value) == value, "conflicting exclusion tokens")
    return set(declared), cited


def extract(blob, receipt, mapping_bytes, mapping_sha256, *, review=False):
    accession = receipt["accession"]
    require(accession in PROFILES, "unsupported accession")
    name, size, answer, eligible_n, retained_n = PROFILES[accession]
    require(receipt["docket"] == "RM26-6-000" and receipt["availability"] == "P",
            "workbook must be admitted public RM26-6-000 material")
    require(receipt["file_name"] == name and type(receipt["byte_size"]) is int
            and receipt["byte_size"] == size and len(blob) == size,
            "attachment does not match accession name or size")
    digest = hashlib.sha256(blob).hexdigest()
    require(receipt["sha256"] == digest, "workbook SHA-256 mismatch")
    require(hashlib.sha256(mapping_bytes).hexdigest() == mapping_sha256, "cell map SHA-256 mismatch")
    mapping = json_object(mapping_bytes)
    require(mapping["schema"] == "fpline.rm26-cell-map/1" and mapping["accession"] == accession
            and mapping["source_sha256"] == digest, "cell map does not cover this exact capture")
    rows, retained = mapping["eligible"], mapping["retained"]
    require(isinstance(rows, list) and len(rows) == eligible_n and
            isinstance(retained, list) and len(retained) == retained_n, "invalid reviewed cohort counts")
    row_fields = {"cid", *ENDPOINTS}
    require(all(isinstance(row, dict) and set(row) in (row_fields, row_fields | {"growth"})
                for row in rows), "missing or unexpected eligible row operand")
    has_growth = ["growth" in row for row in rows]
    require(all(has_growth) or not any(has_growth), "partial eligible growth cell map")
    if all(has_growth):
        growth_cells = {coordinate(row["growth"]) for row in rows}
        operand_cells = {coordinate(row[role]) for row in rows for role in row_fields}
        operand_cells.update(coordinate(mapping[role]) for role in
                             ("ppi_base", "ppi_end", "quantile_lower", "quantile_upper"))
        operand_cells.add(answer)
        if "ppi_series" in mapping:
            operand_cells.add(coordinate(mapping["ppi_series"]))
        require(len(growth_cells) == eligible_n and growth_cells.isdisjoint(operand_cells),
                "growth cells must be distinct from each other and input cells")
    uses = {answer}
    for row in rows:
        uses.update(coordinate(v) for v in row.values())
    uses.update(coordinate(v) for v in retained)
    for role in ("ppi_base", "ppi_end", "quantile_lower", "quantile_upper"):
        uses.add(coordinate(mapping[role]))
    if "ppi_series" in mapping:
        uses.add(coordinate(mapping["ppi_series"]))
    if review:
        require("answer_unit" in mapping and "ppi_series" in mapping and all(has_growth),
                "physical review requires answer units, PPI series and all eligible growth cells")
        declared, cited = review_population(mapping)
        operands = [coordinate(row[key]) for row in rows for key in ENDPOINTS]
        require(len(set(operands)) == len(operands), "reused eligible endpoint locator")
        summary = [answer] + [coordinate(mapping[k]) for k in
                              ("ppi_base", "ppi_end", "quantile_lower", "quantile_upper")]
        require(len(set(summary)) == len(summary) and set(operands).isdisjoint(summary),
                "reused summary or endpoint locator")
        uses.update(cited)
    cells = read_cells(blob, uses)

    def resolve(locator, kind):
        sheet, a1 = locator
        observed = cells[sheet, a1]
        require(observed["kind"] == kind, f"wrong cell type at {sheet}!{a1}")
        return {"sheet": sheet, "cell": a1, **observed}

    def cid(locator):
        result = resolve(locator, "text")
        require(re.fullmatch(r"C[0-9]{6}", result["value"]), "unrecognized CID token")
        return result

    numeric_roles = ENDPOINTS + (("growth",) if all(has_growth) else ())
    eligible_rows = [{"cid": cid(coordinate(row["cid"])), **{
        key: resolve(coordinate(row[key]), "number") for key in numeric_roles}} for row in rows]
    retained_rows = [cid(coordinate(v)) for v in retained]
    eligible_set = {r["cid"]["value"] for r in eligible_rows}
    retained_set = {r["value"] for r in retained_rows}
    require(len(eligible_set) == eligible_n and len(retained_set) == retained_n and
            retained_set <= eligible_set, "duplicate, missing or foreign cohort CID")
    if review:
        for addr, value in cited.items():
            require(resolve(addr, "text")["value"] == value,
                    f"exclusion token differs at {addr[0]}!{addr[1]}")
        excluded = {row["cid"]["value"] for row in mapping["admission"]["exclusions"]}
        require(eligible_set | excluded == declared and eligible_set.isdisjoint(excluded),
                "declared CID population differs from workbook")
    result = {"schema": "fpline.rm26-extracted-cells/1", "accession": accession,
              "file_name": name, "byte_size": len(blob), "source_sha256": digest,
              "mapping_sha256": mapping_sha256, "answer": resolve(answer, "number"),
              "eligible": sorted(eligible_rows, key=lambda r: r["cid"]["value"]),
              "retained": sorted(retained_rows, key=lambda r: r["value"])}
    if "answer_unit" in mapping:
        unit = mapping["answer_unit"]
        require(unit in ("fraction", "percentage_points"), "unsupported answer unit")
        result["answer_unit"] = unit
    for role in ("ppi_base", "ppi_end", "quantile_lower", "quantile_upper"):
        cell = resolve(coordinate(mapping[role]), "number")
        if role.startswith("quantile"):
            require(cell.get("formula") and cell["formula_type"] in ("normal", "shared"),
                    "missing local percentile expression")
        result[role] = cell
    if "ppi_series" in mapping:
        result["ppi_series"] = resolve(coordinate(mapping["ppi_series"]), "text")
    return result


def encode_report(result):
    data = (json.dumps(result, sort_keys=True, separators=(",", ":"), allow_nan=False) + "\n").encode("utf-8")
    require(len(data) <= MAX_REPORT, "extracted report exceeds the guarded reader size bound")
    return data


def verify_report(extracted, data):
    """Match every token and locator. Leave both the saved report and its byte pin intact."""
    report = json_object(data)
    require(set(report) == set(extracted), "extraction fields differ")
    for key, expected in extracted.items():
        observed = report[key]
        if key in ("eligible", "retained"):
            require(isinstance(observed, list) and len(observed) == len(expected),
                    key + " cohort count differs")

            def cid(row):
                value = row["cid"]["value"] if key == "eligible" else row["value"]
                require(isinstance(value, str), "expected CID text")
                return value

            for wanted, actual in zip(expected, sorted(observed, key=cid)):
                if key == "eligible" and actual != wanted:
                    for role, cell in wanted.items():
                        require(actual.get(role) == cell, f"{cid(wanted)} {role} differs at "
                                f"{cell['sheet']}!{cell['cell']}")
                require(wanted == actual, f"{key} row differs at {cid(wanted)}")
        else:
            require(observed == expected and (key != "byte_size" or type(observed) is int), key + " differs")
    return {"accession": extracted["accession"], "source_sha256": extracted["source_sha256"],
            "mapping_sha256": extracted["mapping_sha256"], "report_sha256": hashlib.sha256(data).hexdigest(),
            "eligible_count": len(extracted["eligible"]), "retained_count": len(extracted["retained"]),
            "report_matches_workbook": True, "known_answer_qualified": False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("workbook", type=Path)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("cell_map", type=Path)
    parser.add_argument("--map-sha256", required=True)
    parser.add_argument("--verify-report", type=Path, help="re-read the original workbook and compare a saved report")
    parser.add_argument("--report-sha256", help="independently retained SHA-256 of the saved report")
    parser.add_argument("--file-list", type=Path, help="compare the receipt's file_id to a saved eLibrary listing")
    parser.add_argument("--file-list-sha256", help="independently retained SHA-256 of the listing")
    args = parser.parse_args()
    try:
        require((args.verify_report is None) == (args.report_sha256 is None),
                "supply --verify-report and --report-sha256 together")
        require((args.file_list is None) == (args.file_list_sha256 is None),
                "supply --file-list and --file-list-sha256 together")
        receipt = json_object(read_bounded(args.receipt, 64 * 1024))
        if args.file_list:
            check_listing(pinned_bytes(args.file_list, MAX_MAP, args.file_list_sha256, "file list"), receipt)
        result = extract(read_bounded(args.workbook, max(p[1] for p in PROFILES.values())), receipt,
                         read_bounded(args.cell_map, MAX_MAP), args.map_sha256, review=bool(args.verify_report))
        if args.verify_report:
            result = verify_report(result, pinned_bytes(args.verify_report, MAX_REPORT, args.report_sha256, "report"))
            result["file_list_sha256"] = args.file_list_sha256
        encoded = encode_report(result)
    except (ValueError, KeyError, TypeError, OSError, RuntimeError, zipfile.BadZipFile,
            ET.ParseError, zlib.error) as error:
        parser.exit(2, f"workpaper extraction refused: {error}\n")
    sys.stdout.buffer.write(encoded)


if __name__ == "__main__":
    main()
