#!/usr/bin/env python3
"""Write the Form 6 Page 700 concept map for one of FERC's official taxonomies.

FERC publishes a new Form 6 taxonomy most years. For each one this writes two
files into registries/ferc_xbrl_concepts/:

  form6-<version>.sha256       every document of the package, in sha256sum form
  form6-p700-<version>.toml    the ten Page 700 lines, pinned to that list

Element names, data types and period kinds are read from FERC's own files: the
names from the package's form location references (schedule 700, column b, the
current year), the types from its core schema. Only the line list below, with
its captions and citations, is ours.

  python3 -I scripts/form6_concept_map.py \\
      --package DIR   FERC's form-6-<version>.zip, unpacked (holds taxonomy/form6/)
      --schemas DIR   XBRL International's standard schemas, holding www.xbrl.org/
      --version 2025-04-01 --years 2025 2025

Never uses the network. The same inputs always write the same bytes.
"""

import argparse
import collections
import hashlib
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from urllib.parse import urljoin

FERC = "https://eCollection.ferc.gov/"
OUT = Path(__file__).resolve().parent.parent / "registries/ferc_xbrl_concepts"
PACKAGE_ID = "ferc-form6-taxonomy"
# fpline_xbrl::taxonomy::package_manifest_sha256
MANIFEST_DOMAIN = b"fpline-xbrl.taxonomy-manifest\0\x01"

XS = "{http://www.w3.org/2001/XMLSchema}"
LINK = "{http://www.xbrl.org/2003/linkbase}"
XLINK = "{http://www.w3.org/1999/xlink}"
XBRLI = "http://www.xbrl.org/2003/instance"
XBRLDT = "{http://xbrl.org/2005/xbrldt}"
UTR = "http://www.xbrl.org/2009/utr"

APP_B = "18 CFR 357.2; Order 783 App. B (2013-07-18)"
ORDER_767 = "18 CFR 357.2; Order 767 (2012-09-20)"
# line, rule id, cos slot, required, caption, citation
LINES = [
    ("1", "l01.om", "operating_expense", True, "Operating and Maintenance Expenses", APP_B),
    ("2", "l02.depr", "depreciation", True, "Depreciation Expense", APP_B),
    ("3", "l03.afudc_depr", "afudc_depreciation", True, "AFUDC Depreciation", APP_B),
    ("4", "l04.def_earn_amort", "deferred_earnings_amortisation", True, "Amortization of Deferred Earnings", APP_B),
    ("7c", "l07c.total_return", "return", True, "Total Return on Rate Base", APP_B),
    ("8", "l08.income_tax", "income_tax", True, "Income Tax Allowance", APP_B),
    ("9", "l09.total_cos", "filed_total", True, "Total Cost of Service", APP_B),
    ("10", "l10.total_rev", "revenue", False, "Total Interstate Operating Revenues", APP_B),
    ("11", "l11.barrels", "interstate_barrels", False, "Throughput in Barrels", ORDER_767),
    ("12", "l12.barrel_miles", "interstate_barrel_miles", False, "Throughput in Barrel-Miles", ORDER_767),
]
# The unit each line is filed in. FERC types barrel-miles as a plain integer and
# filers report it as `pure`. FERC's line text names no temperature or pressure,
# so the two volume bases are this project's reading of a barrel, as in 2025-v0.
USD = f'{{ measures = ["{{{XBRLI[:-8]}iso4217}}USD"], output = "USD", currency = "USD" }}'
UNITS = {
    "11": f'{{ measures = ["{{{UTR}}}bbl"], output = "bbl", basis = "BASE-BBL-60F-GSV" }}',
    "12": f'{{ measures = ["{{{XBRLI}}}pure"], output = "bbl-mi", basis = "BASE-BBL-MI-60F-GSV" }}',
}
TYPES = {"11": "volumeItemType", "12": "integerItemType"}


def fail(message):
    sys.exit(f"form6_concept_map: {message}")


def read_documents(package, schemas, entry):
    """Every document the entry point reaches, keyed by its address."""
    found, todo = {}, [entry]
    while todo:
        uri = todo.pop()
        if uri in found:
            continue
        path = package / uri[len(FERC):] if uri.startswith(FERC) else schemas / uri.split("://", 1)[1]
        if not path.is_file():
            fail(f"the package refers to {uri}, which is not at {path}")
        found[uri] = path.read_bytes()
        for node in ET.fromstring(found[uri]).iter():
            if node.tag in (XS + "import", XS + "include"):
                refs = [node.get("schemaLocation")]
            elif node.tag in (LINK + "linkbaseRef", LINK + "schemaRef", LINK + "roleRef", LINK + "arcroleRef", LINK + "loc"):
                refs = [node.get(XLINK + "href")]
            else:
                refs = []
            for ref in [*refs, node.get(XBRLDT + "typedDomainRef")]:
                if ref:
                    todo.append(urljoin(uri, ref).split("#")[0])
    return found


def manifest_digest(version, entry, digests):
    def frame(value):
        return len(value).to_bytes(8, "big") + value

    data = MANIFEST_DOMAIN + b"".join(frame(v.encode()) for v in (PACKAGE_ID, version, entry))
    data += len(digests).to_bytes(8, "big")
    for uri in sorted(digests, key=str.encode):
        data += frame(uri.encode()) + digests[uri]
    return hashlib.sha256(data).hexdigest()


def page_700_names(linkbase):
    """Page 700 line -> the element FERC places in its current-year column."""
    names = collections.defaultdict(set)
    for link in ET.fromstring(linkbase).iter(LINK + "referenceLink"):
        concept = {n.get(XLINK + "label"): n.get(XLINK + "href").split("#")[1] for n in link.iter(LINK + "loc")}
        places = collections.defaultdict(list)
        for ref in link.iter(LINK + "reference"):
            places[ref.get(XLINK + "label")].append({part.tag.split("}")[1]: part.text for part in ref})
        for arc in link.iter(LINK + "referenceArc"):
            for at in places[arc.get(XLINK + "to")]:
                if (at.get("Schedule") or "").startswith("700 ") and at.get("Column") == "b" and at.get("Period") == "Current":
                    names[at["Row"]].add(concept[arc.get(XLINK + "from")])
    return names


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--package", type=Path, required=True)
    ap.add_argument("--schemas", type=Path, required=True)
    ap.add_argument("--version", required=True)
    ap.add_argument("--years", type=int, nargs=2, required=True, metavar=("FIRST", "LAST"),
                    help="first and last report year filed on this taxonomy")
    args = ap.parse_args()

    base = f"{FERC}taxonomy/form6/{args.version}/"
    entry = f"{base}form/form6/form-6_{args.version}.xsd"
    core_uri = f"{base}ferc-core_{args.version}.xsd"
    documents = read_documents(args.package, args.schemas, entry)
    digests = {uri: hashlib.sha256(raw).digest() for uri, raw in documents.items()}

    core = ET.fromstring(documents[core_uri])
    namespace = core.get("targetNamespace")
    declared = {e.get("id"): e for e in core.iter(XS + "element")}
    names = page_700_names(documents[f"{base}ferc-core-ref-form-location_{args.version}_ref.xml"])

    listing = "".join(f"{digests[uri].hex()}  {uri}\n" for uri in sorted(digests, key=str.encode))
    out = [
        f"# Form 6 Page 700, current-year column, on FERC's taxonomy form-6-{args.version}.",
        "# Written by scripts/form6_concept_map.py from FERC's files; do not edit by hand.",
        f"# package_sha256 covers the documents listed in form6-{args.version}.sha256.",
        "",
        "schema_version = 1",
        f'id = "ferc-form6-p700-{args.version}"',
        f'package_id = "{PACKAGE_ID}"',
        f'taxonomy_version = "{args.version}"',
        f'entrypoint = "{entry}"',
        f'package_sha256 = "sha256:{manifest_digest(args.version, entry, digests)}"',
        f'entrypoint_sha256 = "sha256:{digests[entry].hex()}"',
        f'effective_from = "{args.years[0]}-01-01"',
        f'effective_to = "{args.years[1] + 1}-01-01"',
    ]
    for line, rule, slot, required, caption, authority in LINES:
        if len(names[line]) != 1:
            fail(f"line {line} has {len(names[line])} current-year elements in form-6-{args.version}")
        element = declared.get(next(iter(names[line])))
        if element is None:
            fail(f"line {line}'s element is not declared in the core schema")
        prefix, _, local = element.get("type").rpartition(":")
        if local != TYPES.get(line, "monetaryItemType"):
            fail(f"line {line} is declared {local}, which this map has no unit for")
        type_ns = XBRLI if prefix == "xbrli" else "http://www.xbrl.org/dtr/type/numeric"
        kind = element.get(f"{{{XBRLI}}}periodType")
        out += [
            "",
            "[[concepts]]",
            f'id = "f6.p700.{rule}"',
            'form = "6"',
            'page = "700"',
            f'line = "{line}"',
            'column = "b"',
            f'period = "{ {"duration": "annual_duration", "instant": "year_end_instant"}[kind] }"',
            f"required = {str(required).lower()}",
            "collected = true",
            f'concept = "{{{namespace}}}{element.get("name")}"',
            f'declared_type = "{{{type_ns}}}{local}"',
            'transform = "decimal"',
            f"unit = {UNITS.get(line, USD)}",
            "dimensions = []",
            'role = "reported"',
            f'attributes = {{ cos_slot = "{slot}", sign = "+", scale = "{0 if line in UNITS else 2}", caption = "{caption}" }}',
            f'authority = "{authority}; FERC taxonomy form-6-{args.version}"',
        ]
    (OUT / f"form6-{args.version}.sha256").write_text(listing)
    (OUT / f"form6-p700-{args.version}.toml").write_text("\n".join(out) + "\n")
    print(f"{args.version}: {len(documents)} documents, {len(LINES)} lines")


if __name__ == "__main__":
    main()
