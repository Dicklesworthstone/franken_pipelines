"""Offline internal review of a pinned RM26-6 workbook and optional saved fpline result.

Run with Python -I -B. The independent reference computes from source cells.
This tool neither creates an oracle nor grants permission to read or publish one.
"""
import argparse
from decimal import Decimal, localcontext
from fractions import Fraction
from hmac import compare_digest
import math
from pathlib import Path
import re
import sys

RATEBASE = Path(__file__).resolve().parents[2] / "fpline-ratebase"
sys.path[:0] = [str(RATEBASE / "tools"), str(RATEBASE / "tests/fixtures")]
import kahn_reference as reference
import read_rm26_workpaper as source
from read_rm26_workpaper import ENDPOINTS, json_object, pinned_bytes, read_bounded, require

REVIEWS = {
    "nopr": ("20251120-3018", Fraction("-1.423294048624")),
    "final": ("20260424-4000", Fraction("-0.547985307557")),
}
ROLES = ("workbook", "mapping", "report", "tolerance", "oracle")
MAX_TOLERANCE = Fraction(1, 10**9)
ORACLE_KEYS = {"schema", "id", "accession", "expected_pp", "answer_worksheet", "answer_cell",
               "ppi_base", "ppi_end", "rows", "retained_cids", *(k + "_sha256" for k in ROLES[:-1])}


def exact(raw):
    """Read the service's reduced rational format within its integer limits."""
    require(isinstance(raw, str) and re.fullmatch(r"-?[0-9]{1,39}/[0-9]{1,39}", raw),
            "expected a rational numerator/denominator")
    n, d = map(int, raw.split("/"))
    require(-(2**127) <= n < 2**127 and 0 < d < 2**128, "rational outside service bounds")
    value = Fraction(n, d)
    require(raw == f"{value.numerator}/{value.denominator}", "noncanonical rational")
    return value


def decimal_operand(raw):
    require(isinstance(raw, str) and len(raw) <= 128 and re.fullmatch(
        r"[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[Ee][+-]?[0-9]+)?", raw),
        "invalid decimal operand")
    # Enforce the adapter's scale and integer limits before Fraction reduces
    # common factors (e.g. 5e-39 would reduce to a representable denominator).
    sign, digits, exponent = Decimal(raw).as_tuple()
    while exponent < 0 and digits and digits[-1] == 0:
        digits, exponent = digits[:-1], exponent + 1
    require(-38 <= exponent <= 38, "decimal scale outside service bounds")
    value = int("".join(map(str, digits)) or "0") * (-1 if sign else 1) * 10**max(0, exponent)
    require(-(2**127) <= value < 2**127, "operand outside service bounds")
    return Fraction(value, 10**max(0, -exponent))


def keyed(rows, key):
    require(isinstance(rows, list), "expected rows")
    by_id = {}
    for row in rows:
        name = key(row)
        require(isinstance(name, str) and name not in by_id, "duplicate or invalid row identifier")
        by_id[name] = row
    return by_id


def percentile_cells(cell, probability, growth):
    # Literal Excel rectangular references only, including escaped worksheet names.
    require(isinstance(cell["formula"], str), "missing percentile expression")
    expression = cell["formula"].strip()
    match = re.fullmatch(
        r"(?:PERCENTILE|(?:_xlfn\.)?PERCENTILE\.INC)\s*\(\s*"
        r"(?:(?P<sheet>'(?:[^']|'')+'|[\w.]+)!)?"
        r"(?P<start>\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6})\s*:\s*"
        r"(?P<end>\$?[A-Z]{1,3}\$?[1-9][0-9]{0,6})\s*,\s*(?P<p>[^,()]+)\)", expression, re.I | re.ASCII)
    require(match and decimal_operand(match["p"].strip()) == probability,
            "expected the reviewed type-7 percentile and probability")
    sheet = match["sheet"] or cell["sheet"]
    if match["sheet"] and sheet.startswith("'"):
        sheet = sheet[1:-1].replace("''", "'")

    def pair(address):
        _, name = source.coordinate([sheet, address.replace("$", "").upper()])
        letters, row = re.fullmatch(r"([A-Z]+)([0-9]+)", name).groups()
        col = 0
        for letter in letters:
            col = 26 * col + ord(letter) - ord("A") + 1
        return col, int(row)

    left, top = pair(match["start"])
    right, bottom = pair(match["end"])
    x1, x2 = sorted((left, right))
    y1, y2 = sorted((top, bottom))
    require(len(growth) == (x2 - x1 + 1) * (y2 - y1 + 1)
            and all(s == sheet and x1 <= x <= x2 and y1 <= y <= y2
                    for s, a1 in growth for x, y in [pair(a1)]),
            "percentile range differs from eligible growth cells")


def compare_operands(report, oracle):
    rows = keyed(report["eligible"], lambda row: row["cid"]["value"])
    expected = keyed(oracle["rows"], lambda row: row["cid"])
    retained = set(keyed(report["retained"], lambda row: row["value"]))
    retained_expected = set(keyed(oracle["retained_cids"], lambda value: value))
    require(rows.keys() == expected.keys(), "eligible CID mismatch")
    require(retained == retained_expected and retained <= rows.keys(), "retained CID mismatch")
    growth_cells = {(r["growth"]["sheet"], r["growth"]["cell"]) for r in rows.values()}
    require(len(growth_cells) == len(rows), "duplicate growth locator")
    percentile_cells(report["quantile_lower"], Fraction(1, 10), growth_cells)
    percentile_cells(report["quantile_upper"], Fraction(9, 10), growth_cells)
    ppi = []
    for field in ("ppi_base", "ppi_end"):
        value = decimal_operand(report[field]["value"])
        require(value > 0 and value == exact(oracle[field]), field + " differs from oracle or is nonpositive")
        ppi.append(value)
    operands = []
    for cid in sorted(rows):
        row, exp = rows[cid], expected[cid]
        require(set(exp) == {"cid", *ENDPOINTS}, "incorrect oracle row fields")
        values = {}
        for role in ENDPOINTS:
            item = row[role]
            value = decimal_operand(item["value"])
            require(value == exact(exp[role]), f"{cid} {role} differs at {item['sheet']}!{item['cell']}")
            require(value > 0 or (role == "end_cost" and value == 0), f"{cid} invalid {role}")
            values[role] = value
        base = values["base_cost"] / values["base_barrel_miles"]
        end = values["end_cost"] / values["end_barrel_miles"]
        operands.append((cid, end / base - 1, values["base_barrel_miles"]))
    return operands, ppi[1] / ppi[0], retained


def calculate(report, oracle, tolerance):
    operands, ppi, retained = compare_operands(report, oracle)
    result = reference.calculate(operands, ppi)
    require(set(result["retained"]) == retained, "computed inclusive cohort differs from retained CIDs")
    raw = decimal_operand(report["answer"]["value"])
    unit = report["answer_unit"]
    require(unit in ("fraction", "percentage_points"), "missing or unsupported answer unit")
    captured = raw * (100 if unit == "fraction" else 1)
    expected = exact(oracle["expected_pp"])
    observed = Fraction(result["differential_pp"])
    for label, value, target in (("recalculation", observed, expected),
                                 ("answer cell", captured, expected),
                                 ("recalculation versus cell", observed, captured)):
        require(abs(value - target) <= tolerance, label + " outside absolute tolerance")
        require(round(value * 100) == round(expected * 100), label + " display differs")
    return result, operands, captured


def read_sources(args):
    accession, target = REVIEWS[args.review]
    _, byte_count, location, _, _ = source.PROFILES[accession]
    raw = pinned_bytes(args.oracle, source.MAX_REPORT, args.oracle_sha256, "oracle")
    oracle = json_object(raw)
    require(set(oracle) == ORACLE_KEYS and oracle["schema"] == "fpline.rm26-oracle/1"
            and isinstance(oracle["id"], str) and oracle["id"].strip(), "incorrect independent oracle schema")
    require(oracle["accession"] == accession and exact(oracle["expected_pp"]) == target
            and (oracle["answer_worksheet"], oracle["answer_cell"]) == location,
            "wrong oracle review, unrounded target or answer locator")
    pins = {role: oracle[role + "_sha256"] for role in ROLES[:-1]}
    pins["oracle"] = args.oracle_sha256
    require(len(set(pins.values())) == len(ROLES), "five distinct captures required")
    tolerance = json_object(pinned_bytes(args.tolerance, source.MAX_REPORT, pins["tolerance"], "tolerance"))
    require(set(tolerance) == {"schema", "id", "unit", "absolute"}
            and tolerance["schema"] == "fpline.rm26-tolerance/1" and isinstance(tolerance["id"], str)
            and tolerance["id"].strip() and tolerance["unit"] == "percentage_points"
            and 0 <= exact(tolerance["absolute"]) <= MAX_TOLERANCE, "invalid or excessive tolerance")
    book = pinned_bytes(args.workbook, byte_count, pins["workbook"], "workbook")
    mapping = pinned_bytes(args.mapping, source.MAX_REPORT, pins["mapping"], "mapping")
    report = pinned_bytes(args.report, source.MAX_REPORT, pins["report"], "report")
    receipt = json_object(read_bounded(args.receipt, 64 * 1024))
    require(receipt["accession"] == accession, "receipt review mismatch")
    extracted = source.extract(book, receipt, mapping, pins["mapping"], review=True)
    source.verify_report(extracted, report)
    cell_map = json_object(mapping)
    require(set(cell_map) == {"schema", "accession", "source_sha256", "eligible", "retained",
                              "ppi_base", "ppi_end", "ppi_series", "quantile_lower", "quantile_upper",
                              "admission", "answer_unit"}, "unexpected cell map fields")
    owner = cell_map["admission"]
    require(set(owner) == {"vintage", "publication", "barrel_mile_basis", "declared_cids", "exclusions"}
            and isinstance(owner["vintage"], str) and owner["vintage"].strip(), "missing source metadata")
    publication, basis = owner["publication"], owner["barrel_mile_basis"]
    require(isinstance(publication, list) and len(publication) == 2
            and all(type(t) is int for t in publication) and publication[0] <= publication[1],
            "invalid publication interval")
    require(set(basis) == {"id", "liquid", "reference"}
            and basis["liquid"] in ("gsv60f", "nsv60f", "gsv15c", "nsv15c", "observed")
            and all(isinstance(v, str) and v.strip() for v in basis.values()), "invalid barrel-mile basis")
    return extracted, owner, oracle, tolerance, pins


def digest(value):
    require(isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value), "invalid source digest")
    return value


def matches(expected, *values):
    pin = digest(expected)
    return all(compare_digest(pin, digest(value)) for value in values)


def check_evidence(data, binding, pins):
    cut = binding["cut"]
    require(set(cut) == {"anchor", "at", "sequence"} and cut["anchor"].startswith("anc_")
            and type(cut["at"]) is int and type(cut["sequence"]) is int and cut["sequence"] > 0
            and data["original_cut"] == cut and type(data["original_cut"]["at"]) is int
            and type(data["original_cut"]["sequence"]) is int
            and data["source_context"] == "CELL-SRC", "original decision cut mismatch")
    require(matches(binding["workpaper_pin"], data["workpaper_pin"], data["actual_workpaper_pin"])
            and matches(binding["oracle_pin"], data["oracle_pin"]) and matches(pins["oracle"], data["oracle_sha256"]),
            "saved workpaper or oracle pin mismatch")
    evidence = keyed(data["source_evidence"], lambda row: row["role"])
    require(evidence.keys() == pins.keys(), "wrong source roles")
    world = binding["workbook"]["world"]
    require(isinstance(world, str) and world.strip(), "missing world")
    for role, sha in pins.items():
        handle, item = binding[role], evidence[role]
        require(handle["world"] == world and matches(sha, item["sha256"], handle["sha256"])
                and matches(handle["content"], item["blake3"]) and matches(handle["root"], item["cas_root"]),
                role + " evidence mismatch")
        commit = handle["committed"]
        refs = item["references"]
        require(commit["context"] == "CELL-SRC" and type(commit["seq"]) is int
                and isinstance(refs, list) and all(
                    ref["context"] == "CELL-SRC" and type(ref["sequence"]) is int
                    and 0 < ref["sequence"] <= cut["sequence"] and digest(ref["digest"]) for ref in refs)
                and {"context": "CELL-SRC", "sequence": commit["seq"], "digest": digest(commit["digest"])} in refs,
                role + " missing commitment or evidence past decision cut")


def check_cell(wire, cell, label, *, token=False):
    require(wire["location"] == {"sheet": cell["sheet"], "cell": cell["cell"]}
            and wire["raw"] == cell["value"]
            and (wire["untrusted"] is True if token else exact(wire["exact"]) == decimal_operand(cell["value"])),
            label + " token, address or value mismatch")


def check_rows(data, report, operands, retained):
    saved = keyed(data["rows"], lambda row: row["cid"])
    cells = keyed(report["eligible"], lambda row: row["cid"]["value"])
    require(saved.keys() == cells.keys(), "saved operand population mismatch")
    for population, names in (("eligible", set(cells)), ("retained", set(retained))):
        count = data[population + "_count"]
        require(type(count) is int and count == len(names), population + " count mismatch")
        for prefix in ("", "expected_"):
            cids = data[prefix + population + "_cids"]
            require(keyed(cids, lambda cid: cid).keys() == names, "saved " + population + " set mismatch")
    for cid, growth, weight in operands:
        item = saved[cid]
        check_cell(item["cid_cell"], cells[cid]["cid"], cid, token=True)
        for role in ENDPOINTS:
            check_cell(item[role], cells[cid][role], f"{cid} {role}")
        require(exact(item["growth_exact"]) == growth and exact(item["base_weight_exact"]) == weight
                and item["retained"] is (cid in retained), cid + " growth, weight or membership differs")


def check_captures(data, report, admission, binding):
    require(data["vintage"] == admission["vintage"] and data["publication_time"] == admission["publication"]
            and (data["base_year"], data["end_year"]) == (2019, 2024), "vintage or period mismatch")
    basis = data["barrel_mile_basis"]
    require(basis["source_address"] == report["mapping_sha256"]
            and all(basis[k] == admission["barrel_mile_basis"][k] for k in ("id", "reference")),
            "barrel-mile basis mismatch")
    excluded = keyed(data["exclusions"], lambda row: row["cid"]["raw"])
    expected = keyed(admission["exclusions"], lambda row: row["cid"]["value"])
    require(excluded.keys() == expected.keys(), "excluded CID set mismatch")
    for cid in excluded:
        require(excluded[cid]["source_addresses"] == [report["mapping_sha256"]], "exclusion source mismatch")
        for role in ("cid", "reason"):
            check_cell(excluded[cid][role], expected[cid][role], cid + " exclusion " + role, token=True)
    for role in ("base", "end", "series"):
        check_cell(data["ppi"][role], report["ppi_" + role], "PPI " + role, token=role == "series")
    ppi = decimal_operand(report["ppi_end"]["value"]) / decimal_operand(report["ppi_base"]["value"])
    require(exact(data["ppi"]["growth_exact"]) == ppi - 1, "PPI growth mismatch")
    replay = data["captured_replay"]
    require(replay["agrees"] is True and replay["percentile_cohort_matches"] is True
            and replay["missing_retained"] == replay["unexpected_retained"] == []
            and replay["answer_unit"] == report["answer_unit"]
            and replay["report_blake3"] == binding["report"]["content"], "captured replay mismatch")
    check_cell(replay["answer"], report["answer"], "answer")
    for side in ("lower", "upper"):
        part, cell = replay[side + "_percentile"], report["quantile_" + side]
        require(part["cohort_matches"] is True, side + " percentile population mismatch")
        check_cell(part["workbook"], cell, side + " percentile")
        # The service renders SpreadsheetML expressions with Excel's leading equals sign.
        check_cell(part["formula"], {**cell, "value": "=" + cell["formula"]}, side + " percentile formula", token=True)


def display(value):
    hundredths = round(value * 100)
    return ("-" if hundredths < 0 else "") + f"{abs(hundredths) // 100}.{abs(hundredths) % 100:02d}"


def binary64(value):
    require(type(value) in (int, float) and math.isfinite(value), "expected finite binary64")
    return Fraction(value)


def check_numeric(data, target, independent, tolerance, tolerance_hash):
    require(data["tolerance"] == {"id": tolerance["id"], "absolute_pp": tolerance["absolute"],
                                  "registry_source": tolerance_hash}, "tolerance authority mismatch")
    limit = exact(tolerance["absolute"])
    observed = binary64(data["differential_pp"])
    require(abs(observed - independent) <= limit and data["published_display_pp"] == display(target),
            "saved result differs from independent replay")
    check_delta(data["numeric_comparison"], observed, target, limit)


def check_delta(numeric, observed, target, limit):
    delta = observed - target
    require(observed == binary64(numeric["observed_pp"]) and exact(numeric["expected_pp"]) == target
            and exact(numeric["signed_residual_pp"]) == delta and exact(numeric["absolute_error_pp"]) == abs(delta)
            and numeric["within_tolerance"] is True and abs(delta) <= limit, "saved numeric result or residual differs")
    require(numeric["display_matches"] is True
            and numeric["observed_display_hundredths"] == round(observed * 100)
            == round(target * 100) == numeric["expected_display_hundredths"], "saved display differs")


FLAGS = {"execution_authorized", "integrity_signoff", "maop_of_record_claim", "regulatory_compliance_claim",
         "custody_transfer_certified", "filing_claim", "return_to_service", "tariff_effectiveness_claim",
         "hca_designation", "no_leak_claim"}


def check_frame(frame, anchor, review):
    require(type(frame["v"]) is int and frame["v"] == 1 and frame["event"] == "result"
            and frame["verb"] == "ratebase.known_answer" and frame["mode"] == "shadow"
            and frame["refusal"] is None and anchor.startswith("anc_") and frame["anchor"] == anchor,
            "expected the saved shadow result at the requested anchor")
    require(frame["flags"].keys() == FLAGS and all(flag is False for flag in frame["flags"].values()),
            "invalid protected flags")
    data = frame["data"]
    require(data["ka_id"] == "KA-RB-01" and data["oracle"] == review and data["accession"] == REVIEWS[review][0]
            and data["conforms"] is True and data["independent_comparison_conforms"] is True
            and data["known_answer_qualified"] is False and data["physical_workbook_verified"] is False
            and data["structural_mismatches"] == [], "saved verdict or review mismatch")
    return data


def summary(review, report, oracle, tolerance, pins, result, captured, anchor):
    fields = ("full_median", "trimmed_mean", "weighted_trimmed_mean")
    observed = Fraction(result["differential_pp"])
    expected = exact(oracle["expected_pp"])
    with localcontext() as context:
        context.prec = 100

        def decimal(value):
            return str(reference.as_decimal(value))

        return {
            "review": review, "accession": report["accession"], "source_sha256": pins,
            "oracle_id": oracle["id"], "tolerance_id": tolerance["id"], "absolute_pp": tolerance["absolute"],
            "answer_cell": [report["answer"]["sheet"], report["answer"]["cell"]],
            "eligible_count": result["eligible"], "retained_count": len(result["retained"]),
            "quantile_lower": decimal(result["low"]), "quantile_upper": decimal(result["high"]),
            "statistics": {**dict(zip(fields, map(decimal, result["statistics"]))),
                           "diagnostic_band_median": decimal(result["band_median"])},
            "annualized": {**dict(zip(fields, map(str, result["annual"]))), "ppi": str(result["annual_ppi"])},
            "expected_pp": oracle["expected_pp"], "captured_pp": decimal(captured),
            "differential_pp": decimal(observed), "display_pp": display(observed),
            "signed_residual_pp": decimal(observed - expected), "cell_residual_pp": decimal(captured - expected),
            "saved_answer_checked": anchor is not None, "served_anchor": anchor,
            "ppi_cell_vs_bls": "unavailable", "known_answer_qualified": False,
        }


def review_inputs(args):
    report, admission, oracle, tolerance, pins = read_sources(args)
    result, operands, captured = calculate(report, oracle, exact(tolerance["absolute"]))
    if args.answer is not None:
        frame = json_object(read_bounded(args.answer, source.MAX_REPORT))
        binding = json_object(read_bounded(args.binding, source.MAX_MAP))
        data = check_frame(frame, args.anchor, args.review)
        check_evidence(data, binding, pins)
        check_rows(data, report, operands, set(result["retained"]))
        check_captures(data, report, admission, binding)
        check_numeric(data, exact(oracle["expected_pp"]), Fraction(result["differential_pp"]),
                      tolerance, pins["tolerance"])
        cache = data["captured_replay"]["answer_comparison"]
        require(cache["status"] == "compared", "missing answer cell comparison")
        check_delta(cache["numeric"], binary64(data["differential_pp"]), captured, MAX_TOLERANCE)
    output = summary(args.review, report, oracle, tolerance, pins, result, captured, args.anchor)
    output["vintage"] = admission["vintage"]
    output["publication_time"] = admission["publication"]
    output["excluded_count"] = len(admission["exclusions"])
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--review", required=True, choices=REVIEWS)
    parser.add_argument("--oracle-sha256", required=True, help="independently supplied lowercase hex digest")
    for role in (*ROLES, "receipt"):
        parser.add_argument("--" + role, required=True, type=Path)
    parser.add_argument("--answer", type=Path, help="one saved fpline JSON result")
    parser.add_argument("--binding", type=Path, help="original WorkpaperKnownAnswer capture handles")
    parser.add_argument("--anchor", help="expected served read anchor")
    args = parser.parse_args()
    if sum(item is not None for item in (args.answer, args.binding, args.anchor)) not in (0, 3):
        parser.error("supply --answer, --binding and --anchor together")
    try:
        encoded = source.encode_report(review_inputs(args))
    except (ValueError, KeyError, TypeError, AttributeError, IndexError, ArithmeticError, RuntimeError,
            OSError, source.zipfile.BadZipFile, source.ET.ParseError, source.zlib.error) as error:
        parser.exit(2, f"RM26 comparison refused: {error}\n")
    sys.stdout.buffer.write(encoded)


if __name__ == "__main__":
    main()
