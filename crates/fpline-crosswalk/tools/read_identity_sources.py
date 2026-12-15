"""Offline BD-288 source extraction for internal crosswalk review.

The custodian supplies the review SHA-256 out of band. No networking, source
registration, issuer assertion, audit verdict or permission grant happens here.
"""
import argparse
import calendar
import csv
from decimal import Decimal
from fractions import Fraction
from hashlib import sha256
from hmac import compare_digest
import io
import json
from pathlib import Path
import re
import sys
import tomllib
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "crates/fpline-ratebase/tools"))
import read_rm26_workpaper as xlsx

KEYS = {"opid": "phmsa.files.opid_list", "county": "phmsa.files.npms_county_mileage",
        "eia": "eia.files.ngqs_176"}
GRAINS = {"opid": "phmsa_opid", "county": "npms_county_mileage", "eia": "eia176_company"}
FIELDS = {"opid": {"opid", "operator_name", "status"},
          "county": {"opid", "operator_name", "county_fips", "state", "commodity", "miles"},
          "eia": {"eia_company_id", "company_name", "state", "report_year"}}
PARSER = "fpline.identity-sources"
VERSION = "1"
# A matching review and receipt cannot turn the BD-049 pending notice into policy evidence.
PENDING_NOTICE_SHA256 = "d3e53a655ff43b71f6de668f1a30f473a7f02a0979ce6047865bf5e919d0628a"
MAX_ROWS = 100_000
MAX_RAW = 64 << 20
MAX_REPORT = 256 << 20
SCOPE = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9._-]{0,254}[A-Za-z0-9])?")
HEX = re.compile(r"[0-9a-f]{64}")


class Refused(ValueError):
    def __init__(self, code, why):
        super().__init__(why)
        self.code = code


def check(condition, code, why):
    if not condition:
        raise Refused(code, why)


def encode(value):
    return (json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                       allow_nan=False) + "\n").encode()


def pin(value):
    return sha256(value).hexdigest()


def digest(value):
    check(isinstance(value, str) and HEX.fullmatch(value) and value != "0" * 64,
          246, "missing or invalid source digest")
    return value


def timestamp(value):
    check(type(value) is int and 0 <= value < 253402300800, 221, "invalid source time")
    return value


def token(value):
    return (isinstance(value, str) and 0 < len(value.encode()) <= 4096 and bool(value.strip())
            and all(ord(c) >= 32 and not 127 <= ord(c) <= 159 for c in value))


def bound_file(path, size, expected):
    data = xlsx.read_bounded(path, size)
    check(compare_digest(pin(data), digest(expected)), 246, "file differs from independent SHA-256")
    return data


def one(rows, field, key, code):
    matches = [r for r in rows if r.get(field) == key]
    check(len(matches) == 1, code, "missing or ambiguous " + field)
    return matches[0]


def check_source(role, item, registry, review, seq):
    raw = item["raw"]
    key = KEYS[role]
    check(raw["source_key"] == key, 246, "wrong dataset for receipt")
    check(item["classification"] == "public", 343, "only public tables may enter")
    check(item["acquisition"] == ("manual" if role == "opid" else "harvester"),
          342, "incorrect acquisition path")
    if role == "opid":
        check(token(item["who_role"]) and token(item["how"]), 246, "missing manual receipt")
    check(token(item["receipt_id"]) and token(item["release"]), 246, "missing release or receipt")
    digest(raw["cas_root"])
    digest(raw["raw_sha256"])
    if "raw_id" in raw:
        check(raw["raw_id"] == "raw_" + raw["cas_root"][:16], 246, "CAS receipt mismatch")
    check(type(raw["bytes"]) is int and 0 < raw["bytes"] <= MAX_RAW, 246, "invalid size")
    check(type(raw["cell_src_seq"]) is int and 0 < raw["cell_src_seq"] <= seq,
          208, "receipt beyond CELL-SRC anchor")
    check(timestamp(raw["retrieved_at_unix"]) <= timestamp(item["available_at"]) <= review["reviewed_at"],
          208, "source unavailable when reviewed")
    valid = item["valid"]
    check(set(valid) == {"start", "end"} and timestamp(valid["start"]) < timestamp(valid["end"]),
          221, "invalid physical validity")
    url = raw["locator"]
    check(token(url) and url.isascii() and " " not in url and "\\" not in url,
          246, "invalid receipt locator")
    loc = urlsplit(url)
    check(loc.scheme == "https" and not loc.query and not loc.fragment and ".." not in loc.path.split("/"),
          342, "expected a keyless HTTPS download")
    if role == "opid":
        check(loc.netloc == "www.phmsa.dot.gov" and re.fullmatch(
            r"/sites/phmsa\.dot\.gov/files/[0-9]{4}-(?:0[1-9]|1[0-2])/Pipeline%20Operators%20-%20OpIDs\.xlsx",
            loc.path), 246, "expected dated OPID workbook")
    elif role == "county":
        check(loc.netloc == "npms.phmsa.dot.gov" and
              loc.path == "/Documents/NPMS_Active_Pipe_County_Mileage.xlsx",
              343, "only the public county mileage workbook is supported")
    else:
        check(loc.netloc in ("www.eia.gov", "eia.gov") and loc.path.startswith("/naturalgas/ngqs/")
              and not loc.path.endswith("/")
              and item.get("scope") == "eia176_company_only", 343, "expected the NGQS company table only")
    card = one(registry.get("sources", []), "source_key", key, 240)
    terms = one(registry.get("access_terms", []), "id", card.get("access_terms"), 340)
    check(terms.get("artifact_scope") == key.replace(".", "/"),
          340, "terms do not cover this identity source")
    check(isinstance(card.get("parser_ids"), list) and PARSER in card["parser_ids"],
          240, "identity reader missing from source card")
    template = card["url_template"]
    if role == "opid":
        template = template.replace("{yyyy-mm}", loc.path.split("/")[-2])
        # Survey's network URL grammar refuses escaped spaces. A manual
        # directory card binds exactly the canonical workbook in that folder.
        if template.endswith("/"):
            template += "Pipeline%20Operators%20-%20OpIDs.xlsx"
    check(terms["licence_class"] == "L0", 343, "restricted source class")
    check(card["access"] == "public_keyless" and terms["key_requirement"] == "none",
          342, "source is not keyless")
    check(terms.get("valid") is True and terms.get("terms_sha256") is not None
          and terms["terms_sha256"] == item.get("terms_sha256"),
          340, "unresolved or changed access terms")
    robots = terms.get("robots", {})
    check(isinstance(robots, dict) and PENDING_NOTICE_SHA256 not in
          (terms["terms_sha256"], terms.get("licence_sha256"), robots.get("sha256")),
          340, "pending notice is not policy evidence")
    check(template == url, 240, "receipt locator differs from SourceCard")
    digest(item["terms_sha256"])
    if role == "opid":
        check(terms["access_method"] == "manual_import", 342, "OPID requires manual import")
    else:
        check(terms["access_method"] in ("http_get", "public_download")
              and terms["automated_access"] == "permitted", 340, "bulk permission unresolved")
    check(item["format"] == "xlsx" or (role == "eia" and item["format"] == "csv"),
          242, "unsupported source format")
    check(token(item["table"]) and type(item["header_row"]) is int
          and 1 <= item["header_row"] <= 1_048_576, 242, "invalid table locator")
    if item["format"] == "csv":
        check(item["header_row"] == 1, 242, "CSV must start at its header")
    cols = item["columns"]
    check(isinstance(cols, list) and 1 <= len(cols) <= 256
          and all(isinstance(c, list) and len(c) == 2 and all(map(token, c)) for c in cols),
          242, "expected ordered field and header pairs")
    names = {field for field, _ in cols}
    check(len(names) == len(cols) == len({header for _, header in cols}), 242, "duplicate field or header")
    extra = names - FIELDS[role]
    check(FIELDS[role] <= names and (not extra or (role == "opid" and
          all(re.fullmatch(r"flag:[A-Za-z0-9._-]+", field) for field in extra))),
          242, "unexpected source column set")


def read_release(args):
    check(args.cut is not None and args.sequence is not None, 221, "specify a decision and CELL-SRC cut")
    review_bytes = bound_file(args.review, 1 << 20, args.review_sha256)
    review = xlsx.json_object(review_bytes)
    check(review.get("schema") == "fpline.identity-review/1" and review.get("approved") is True,
          246, "missing independent review")
    check(timestamp(review["reviewed_at"]) <= timestamp(args.cut), 208, "review beyond decision")
    manifest_bytes = bound_file(args.manifest, 1 << 20, review["manifest_sha256"])
    manifest = xlsx.json_object(manifest_bytes)
    check(manifest.get("schema") == "fpline.identity-sources/1" and
          set(manifest["sources"]) == KEYS.keys(), 246, "expected three source roles")
    check(SCOPE.fullmatch(manifest["vintage"]) and SCOPE.fullmatch(review["reviewer"])
          and SCOPE.fullmatch(manifest["curator"])
          and review["reviewer"].casefold() != manifest["curator"].casefold(),
          246, "separate curator and reviewer required")
    registry = tomllib.loads(bound_file(args.registry, 4 << 20, manifest["registry_sha256"]).decode())
    sources = manifest["sources"]
    for role, item in sources.items():
        check_source(role, item, registry, review, args.sequence)
    check(len({s["receipt_id"] for s in sources.values()}) == len(KEYS),
          246, "reused receipt identifier")
    for field in ("raw_sha256", "cas_root"):
        check(len({s["raw"][field] for s in sources.values()}) == len(KEYS), 246, "reused source " + field)
    return manifest, review


def letters(index):
    result = ""
    while index:
        index, offset = divmod(index - 1, 26)
        result = chr(ord("A") + offset) + result
    return result


def xlsx_rows(blob, item):
    """Only the reviewed sheet is resolved. Blank styled cells carry no tokens."""
    sheet = item["table"]
    width = len(item["columns"])
    wanted = {letters(i + 1): i for i in range(width)}
    previous = 0
    for _, table, strings in xlsx.read_worksheets(blob, [sheet]):
        data = table.findall(xlsx.SHEET + "sheetData")
        check(len(data) == 1, 242, "missing or ambiguous worksheet data")
        for row in data[0].findall(xlsx.SHEET + "row"):
            label = row.attrib["r"]
            check(re.fullmatch(r"[1-9][0-9]{0,6}", label) and previous < int(label) <= 1_048_576,
                  242, "invalid worksheet row order")
            previous = int(label)
            if previous < item["header_row"]:
                continue
            values = [""] * width
            seen = set()
            for cell in row.findall(xlsx.SHEET + "c"):
                ref = cell.attrib["r"]
                m = re.fullmatch(r"([A-Z]{1,3})([1-9][0-9]*)", ref)
                check(m and m[2] == label and ref not in seen, 242, "invalid or repeated coordinate")
                seen.add(ref)
                check(cell.find(xlsx.SHEET + "f") is None, 242, "formula in source table")
                if len(cell) == 0:
                    continue
                check(m[1] in wanted, 242, "unexpected populated column")
                if cell.get("t") == "b":
                    values_b = cell.findall(xlsx.SHEET + "v")
                    check(len(values_b) == 1 and values_b[0].text in ("0", "1"), 242, "invalid Boolean")
                    value = values_b[0].text
                else:
                    value = xlsx.cell_data(cell, strings)["value"]
                values[wanted[m[1]]] = value
            if any(values):
                yield previous, values


def csv_rows(blob):
    # Use logical record numbers even when a quoted field contains a line break.
    reader = csv.reader(io.StringIO(blob.decode("utf-8-sig"), newline=""), strict=True)
    for n, row in enumerate(reader, 1):
        if row:
            yield n, row


def integer(raw, maximum):
    check(re.fullmatch(r"[0-9]{1,10}", raw) and 1 <= int(raw) <= maximum, 242, "invalid positive integer")
    return int(raw)


def miles(raw):
    check(len(raw) <= 128 and re.fullmatch(r"[+]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[Ee][+-]?[0-9]{1,3})?",
                                          raw), 242, "invalid nonnegative mileage")
    value = Decimal(raw)
    check(-38 <= value.as_tuple().exponent <= 38 and value.adjusted() <= 37, 242, "mileage outside scale bounds")
    quantity = Fraction(value)
    check(quantity.numerator < 2**127, 242, "mileage exceeds exact quantity range")
    return quantity


def rational(value):
    return f"{value.numerator}/{value.denominator}"


def typed_row(role, raw):
    check(all(token(v) or (k.startswith("flag:") and v == "") for k, v in raw.items()),
          242, "missing or invalid source token")
    if role == "opid":
        return {"opid": integer(raw["opid"], 99999), "operator_name": raw["operator_name"],
                "status": raw["status"],
                "system_type_flags": {k[5:]: v for k, v in raw.items() if k.startswith("flag:")}}
    state = raw["state"]
    check(re.fullmatch(r"[A-Z]{2}", state), 242, "invalid state")
    if role == "eia":
        check(re.fullmatch(r"[12][0-9]{3}", raw["report_year"]), 242, "invalid report year")
        return {"eia_company_id": integer(raw["eia_company_id"], 2**32 - 1),
                "company_name": raw["company_name"], "state": state, "report_year": int(raw["report_year"])}
    code = raw["county_fips"]
    check(re.fullmatch(r"[0-9]{4,5}", code) and not code.endswith("000") and int(code) >= 1001,
          242, "invalid county FIPS")
    return {"opid": integer(raw["opid"], 99999), "operator_name": raw["operator_name"],
            "county_fips": code.zfill(5), "state": state, "commodity": raw["commodity"],
            "miles": rational(miles(raw["miles"])), "unit": "mile"}


def parse_table(role, item, blob):
    check(len(blob) == item["raw"]["bytes"] and pin(blob) == item["raw"]["raw_sha256"],
          246, "source does not match its receipt")
    stream = xlsx_rows(blob, item) if item["format"] == "xlsx" else csv_rows(blob)
    fields, headers = zip(*item["columns"])
    rows = []
    expanded_bytes = 0
    ids = set()
    try:
        header = next(stream, None)
        check(header == (item["header_row"], list(headers)), 242, "missing, moved or changed headers")
        for number, cells in stream:
            check(len(rows) < MAX_ROWS and len(cells) == len(fields), 242, "row or column bound")
            # A small shared string table can expand into millions of tokens.
            expanded_bytes += sum(len(cell.encode()) for cell in cells)
            check(expanded_bytes <= MAX_RAW and (len(rows) + 1) * len(fields) <= 2_000_000,
                  270, "expanded table exceeds input bound")
            raw = dict(zip(fields, cells))
            values = typed_row(role, raw)
            if role == "opid":
                check(values["opid"] not in ids, 242, "duplicate OPID in operator list")
                ids.add(values["opid"])
            record = {"row": number, "raw": raw, "values": values}
            if role == "eia":
                # A single annual release can contain several report years.
                year = values["report_year"]
                start, end = (calendar.timegm((y, 1, 1, 0, 0, 0)) for y in (year, year + 1))
                record["valid"] = intersect(item["valid"], {"start": start, "end": end})
            rows.append(record)
    except Refused:
        raise
    except (ValueError, KeyError, TypeError, IndexError, OSError, RuntimeError, OverflowError,
            csv.Error, xlsx.zipfile.BadZipFile, xlsx.ET.ParseError, xlsx.zlib.error) as error:
        raise Refused(242, f"invalid {role} table") from error
    check(rows, 242, "empty source table")
    # Shared provenance is carried once per table. Source, row and field identify
    # each individual token, even when two companies have identical names.
    schema = {"table": item["table"], "header_row": item["header_row"], "format": item["format"],
              "role": role, "columns": item["columns"], "parser": PARSER, "version": VERSION}
    return {"schema_sha256": pin(encode(schema)), "parser": {"parser": PARSER, "parser_version": VERSION},
            "source": item, "columns": {name: letters(i) if item["format"] == "xlsx" else heading
                                        for i, (name, heading) in enumerate(item["columns"], 1)},
            "rows": rows}


def intersect(left, right):
    valid = {"start": max(left["start"], right["start"]), "end": min(left["end"], right["end"])}
    check(valid["start"] < valid["end"], 208, "disjoint source validity intervals")
    return valid


def geography(rows):
    totals = {}
    states_by_fips, fips_by_state = {}, {}
    for record in rows:
        row = record["values"]
        prefix, state = row["county_fips"][:2], row["state"]
        check(states_by_fips.setdefault(prefix, state) == state
              and fips_by_state.setdefault(state, prefix) == prefix, 242, "inconsistent FIPS and state codes")
        entry = totals.setdefault(row["opid"], {"states": set(), "counties": set(),
                                                 "miles": Fraction(), "source_rows": []})
        entry["source_rows"].append(record["row"])
        distance = Fraction(row["miles"])
        entry["miles"] += distance
        if distance > 0:
            entry["states"].add(state)
            entry["counties"].add(row["county_fips"])
    return {str(key): {"states": sorted(group["states"]), "counties": sorted(group["counties"]),
                       "miles": rational(group["miles"]), "source_rows": group["source_rows"]}
            for key, group in sorted(totals.items())}


def admission(at, sources, terms):
    return {"available_to_decider": {"at": at}, "admission_restrictions": {
        "label": ["internal"], "rights": [{"source": s, "terms": digest(terms)} for s in sources]}}


def extract(args):
    manifest, review = read_release(args)
    tables = {}
    for role in KEYS:
        item = manifest["sources"][role]
        tables[role] = parse_table(role, item, xlsx.read_bounded(getattr(args, role), MAX_RAW))
    hashes = {role: table["source"]["raw"]["raw_sha256"] for role, table in tables.items()}
    at = max(item["available_at"] for item in manifest["sources"].values())
    shared = {
        "source": review["manifest_sha256"], "vintage": manifest["vintage"],
        "opid_sha256": hashes["opid"], "county_mileage_sha256": hashes["county"],
        "eia176_company_sha256": hashes["eia"], "review_source": args.review_sha256,
        **admission(at, [review["manifest_sha256"]], review["manifest_terms_sha256"]),
        "review_admission": admission(review["reviewed_at"], [args.review_sha256], review["review_terms_sha256"]),
    }
    return {"schema": "fpline.identity-tables/1", "manifest": shared, "registry_sha256": manifest["registry_sha256"],
            "tables": tables, "geography": geography(tables["county"]["rows"])}


def evidence(report, selector):
    """Emit one guarded snapshot, deliberately without any issuer/entity assertion."""
    role, sep, rest = selector.partition(":")
    label, _, field = rest.partition(":")
    check(sep and role in KEYS and re.fullmatch(r"[1-9][0-9]{0,6}", label), 246, "expected role:row:field")
    table = report["tables"][role]
    row = one(table["rows"], "row", int(label), 246)
    check(field in row["raw"] and row["raw"][field], 246, "missing field at evidence locator")
    item = table["source"]
    raw = item["raw"]
    column = table["columns"][field]
    ref = pin(encode([report["manifest"]["source"], role, item["table"], label, column]))
    return {"ref_id": "ev-" + ref, "type": "snapshot", "grain": GRAINS[role],
            "source_key": KEYS[role], "url": raw["locator"], "retrieved_at_unix": raw["retrieved_at_unix"],
            "raw_sha256": raw["raw_sha256"], "content_digest": raw["cas_root"],
            "schema_sha256": table["schema_sha256"], "parser": table["parser"],
            "table": item["table"], "row": label, "column": column, "valid": row.get("valid", item["valid"]),
            "manifest": report["manifest"],
            **admission(item["available_at"], [raw["raw_sha256"], raw["cas_root"], table["schema_sha256"]],
                        item["terms_sha256"])}


def candidate_request(report, request):
    """Build the existing crosswalk_candidates wire input for a named comparison set."""
    query, policy = request.get("query"), request.get("policy")
    check(request.keys() <= {"opids", "eia_rows", "policy", "query"}
          and isinstance(query, dict) and {"source", "id", "valid"} <= query.keys()
          and isinstance(policy, dict) and set(policy) == {
              "source", "id", "state_threshold", "county_threshold", "coordinate_reference",
              "lat_tol_microdegrees", "lon_tol_microdegrees"}, 242, "expected a query and comparison policy")
    digest(query["source"])
    digest(policy["source"])
    opids, eia_rows = request.get("opids", []), request.get("eia_rows", [])
    for selected in (opids, eia_rows):
        check(isinstance(selected, list) and all(type(n) is int and n > 0 for n in selected)
              and len(set(selected)) == len(selected), 242, "expected distinct positive identifiers")
    check(0 < len(opids) + len(eia_rows) <= 4096, 242, "invalid candidate count")
    operators = {r["values"]["opid"]: r for r in report["tables"]["opid"]["rows"]}
    op_valid = report["tables"]["opid"]["source"]["valid"]
    geo_valid = report["tables"]["county"]["source"]["valid"]
    universe = []

    def profile(identifier, name, valid, row, geo=None):
        check(len(name.encode()) <= 4096, 270, "candidate name exceeds the wire bound")
        # Bind each comparison to the precise source row and its dependencies.
        source = pin(encode([report["manifest"], PARSER, VERSION, identifier, row, geo]))
        return {"id": identifier, "source": source, "valid": valid, "name": {"available": name},
                "commodity": {"unavailable": "no-common-commodity-mapping"},
                "coordinates": {"unavailable": "no-public-coordinates"}}

    def members(geo, field, scheme):
        if not geo or not geo[field]:
            return {"unavailable": "no-positive-mileage" if geo else "no-county-observation"}
        check(len(geo[field]) <= 4096, 270, "too many geography members")
        return {"available": {"scheme": scheme, "members": geo[field]}}

    for opid in sorted(opids):
        check(opid in operators, 246, "requested OPID absent from this vintage")
        operator = operators[opid]
        geo = report["geography"].get(str(opid))
        # Geography is time-specific. Never carry a later footprint back to
        # a query about an earlier year, or treat an empty set as disagreement.
        valid = intersect(op_valid, geo_valid) if geo else op_valid
        entry = profile(f"opid-{opid}", operator["values"]["operator_name"], valid, operator, geo)
        entry.update(states=members(geo, "states", "usps"), counties=members(geo, "counties", "fips"))
        universe.append(entry)
    if eia_rows:
        companies = {r["row"]: r for r in report["tables"]["eia"]["rows"]}
        for number in sorted(eia_rows):
            check(number in companies, 246, "missing EIA company row")
            row = companies[number]
            values = row["values"]
            entry = profile(f"eia176-{values['eia_company_id']}-row-{number}",
                            values["company_name"], row["valid"], row)
            # A company's reported state does not establish a pipeline footprint.
            entry.update(states={"unavailable": "no-mileage-footprint"},
                         counties={"unavailable": "no-mileage-footprint"})
            universe.append(entry)
    result = {"universe": universe, "policy": policy, "query": query}
    check(len(encode({"recipe": "crosswalk_candidates", "crosswalk_json": encode(result).decode()}))
          <= 1024 * 1024, 270, "candidate request exceeds the wire bound")
    return result


def run(args):
    report = extract(args)
    if args.evidence is not None:
        return evidence(report, args.evidence)
    if args.candidates is not None:
        return candidate_request(report, xlsx.json_object(xlsx.read_bounded(args.candidates, 1 << 20)))
    if args.manifest_only:
        return report["manifest"]
    if args.summary or args.verify is not None:
        rebuilt = encode(report)
        check(len(rebuilt) <= MAX_REPORT, 270, "report exceeds output bound")
        if args.verify is not None:
            check(xlsx.read_bounded(args.verify, MAX_REPORT) == rebuilt, 247, "saved report differs from reparse")
        return {"report_sha256": pin(rebuilt), "manifest": report["manifest"],
                "row_counts": {role: len(table["rows"]) for role, table in report["tables"].items()},
                "planning_estimates": {"opid": 17200, "county": 15500},
                "operators_with_county_rows": len(report["geography"]),
                "reparse_verified": bool(args.verify)}
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    for name in ("review", "review-sha256", "manifest", *KEYS):
        parser.add_argument("--" + name, required=True)
    parser.add_argument("--registry", default=ROOT / "registries/sources.toml")
    parser.add_argument("--cut", type=int, help="decision time, UTC Unix seconds")
    parser.add_argument("--sequence", type=int, help="served CELL-SRC sequence")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--summary", action="store_true")
    group.add_argument("--verify", metavar="SAVED_REPORT")
    group.add_argument("--manifest-only", action="store_true")
    group.add_argument("--evidence", metavar="ROLE:ROW:FIELD")
    group.add_argument("--candidates", metavar="QUERY_JSON")
    args = parser.parse_args()
    try:
        data = encode(run(args))
        check(len(data) <= MAX_REPORT, 270, "report exceeds output bound")
    except Refused as error:
        print(f"FPLINE-REF-{error.code}: {error}", file=sys.stderr)
        return 1
    except (OSError, ValueError, TypeError, KeyError, AttributeError, RecursionError):
        print("FPLINE-REF-246: missing or invalid review, source or receipt", file=sys.stderr)
        return 1
    sys.stdout.buffer.write(data)
    return 0


if __name__ == "__main__":
    sys.exit(main())
