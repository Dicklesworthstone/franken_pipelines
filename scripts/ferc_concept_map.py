#!/usr/bin/env python3
"""Write the concept map of one FERC schedule for one of FERC's official taxonomies.

It covers Page 700 of Form 6 (oil) and Page 520 of Form 2 (gas). FERC publishes
new taxonomies most years. For each one this writes two files into
registries/ferc_xbrl_concepts/:

  form6-<version>.sha256       every document of the package, in sha256sum form
  form6-p700-<version>.toml    the schedule's lines, pinned to that list

Element names, data types and period kinds are read from FERC's own files: the
names from the package's form location references (one schedule and column, the
current year), the types from its core schema. Only the line lists below, with
their captions and citations, are ours.

  python3 -I scripts/ferc_concept_map.py --form 6 \\
      --package DIR   FERC's form-6-<version>.zip, unpacked (holds taxonomy/form6/)
      --schemas DIR   XBRL International's standard schemas, holding www.xbrl.org/
      --version 2025-04-01 --years 2025 2025

Never uses the network. The same inputs always write the same bytes.
"""

import argparse
import collections
import dataclasses
import hashlib
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from urllib.parse import urljoin

FERC = "https://eCollection.ferc.gov/"
OUT = Path(__file__).resolve().parent.parent / "registries/ferc_xbrl_concepts"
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
PAGE_700_LINES = [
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
FORM_2 = "18 CFR 260.1; FERC Form No. 2, page 520, Gas Account - Natural Gas"
# line, rule id, required, caption. Most filers itemize lines 15 and 29 by a type they
# type in, with or without the line itself, so the items have rows of their own.
PAGE_520_LINES = [
    ("3", "l03.purchases", False, "Gas Purchases"),
    ("4", "l04.gathering_in", False, "Gas of Others Received for Gathering"),
    ("5", "l05.transmission_in", False, "Gas of Others Received for Transmission"),
    ("6", "l06.distribution_in", False, "Gas of Others Received for Distribution"),
    ("7", "l07.contract_storage_in", False, "Gas of Others Received for Contract Storage"),
    ("8", "l08.processing_in", False, "Gas of Others Received for Production, Extraction or Processing"),
    ("9", "l09.exchange_in", False, "Exchanged Gas Received from Others"),
    ("10", "l10.imbalance_in", False, "Gas Received as Imbalances"),
    ("11", "l11.by_others_in", False, "Receipts of the Filer's Gas Transported by Others"),
    ("12", "l12.storage_withdrawal", False, "Other Gas Withdrawn from Storage"),
    ("13", "l13.shipper_fuel", False, "Gas Received from Shippers as Compressor Station Fuel"),
    ("14", "l14.shipper_lauf", False, "Gas Received from Shippers as Lost and Unaccounted For"),
    ("15", "l15.other_in", False, "Other Receipts"),
    ("15.n", "l15n.other_in_item", False, "Other Receipts, one type"),
    ("16", "l16.receipts", True, "Total Receipts"),
    ("18", "l18.sales", False, "Gas Sales"),
    ("19", "l19.gathering_out", False, "Deliveries of Gas Gathered for Others"),
    ("20", "l20.transmission_out", False, "Deliveries of Gas Transported for Others"),
    ("21", "l21.distribution_out", False, "Deliveries of Gas Distributed for Others"),
    ("22", "l22.contract_storage_out", False, "Deliveries of Contract Storage Gas"),
    ("23", "l23.processing_out", False, "Gas of Others Delivered for Production, Extraction or Processing"),
    ("24", "l24.exchange_out", False, "Exchange Gas Delivered to Others"),
    ("25", "l25.imbalance_out", False, "Gas Delivered as Imbalances"),
    ("26", "l26.to_others_out", False, "Deliveries of Gas to Others for Transportation"),
    ("27", "l27.storage_injection", False, "Other Gas Delivered to Storage"),
    ("28", "l28.station_fuel", False, "Gas Used for Compressor Station Fuel"),
    ("29", "l29.other_out", False, "Other Deliveries and Gas Used for Other Operations"),
    ("29.n", "l29n.other_out_item", False, "Other Deliveries and Gas Used for Other Operations, one type"),
    ("30", "l30.deliveries", True, "Total Deliveries"),
    ("32", "l32.lauf", True, "Gas Losses and Gas Unaccounted For"),
    ("34", "l34.total", True, "Total Deliveries, Gas Losses and Unaccounted For"),
]
USD = ("monetaryItemType", f'{{ measures = ["{{{XBRLI[:-8]}iso4217}}USD"], output = "USD", currency = "USD" }}')
# FERC types barrel-miles as a plain integer and filers report it as `pure`. Its
# line text names no temperature or pressure, so the two volume bases are this
# project's reading of a barrel, as in 2025-v0.
BARRELS = ("volumeItemType", f'{{ measures = ["{{{UTR}}}bbl"], output = "bbl", basis = "BASE-BBL-60F-GSV" }}')
BARREL_MILES = ("integerItemType", f'{{ measures = ["{{{XBRLI}}}pure"], output = "bbl-mi", basis = "BASE-BBL-MI-60F-GSV" }}')
DTH = ("energyItemType", f'{{ measures = ["{{{UTR}}}dth"], output = "Dth", basis = "BTU-IT" }}')


@dataclasses.dataclass(frozen=True)
class Row:
    line: str
    rule: str
    required: bool
    declared: tuple  # the data type FERC must have declared, and the unit it is filed in
    attributes: str
    authority: str
    # The dimensions the line is reported by; the filer types in each member.
    dimensions: tuple = ()


@dataclasses.dataclass(frozen=True)
class Schedule:
    page: str
    column: str
    # The dimension FERC gives for the whole schedule, or None. Page 520 is filed
    # once for each pipeline system.
    dimension: str | None
    rows: list


def page_700_row(line, rule, slot, required, caption, authority):
    declared = {"11": BARRELS, "12": BARREL_MILES}.get(line, USD)
    scale = 2 if declared is USD else 0
    attributes = f'cos_slot = "{slot}", sign = "+", scale = "{scale}", caption = "{caption}"'
    return Row(line, rule, required, declared, attributes, authority)


def page_520_row(line, rule, required, caption):
    items = {"15.n": ("TypeOfGasUsagesReceivedFromOtherOperations",), "29.n": ("TypeOfGasUsagesForOtherOperations",)}
    attributes = f'sign = "+", scale = "0", caption = "{caption}"'
    return Row(line, rule, required, DTH, attributes, FORM_2, ("SystemName", *items.get(line, ())))


SCHEDULES = {
    "6": Schedule("700", "b", None, [page_700_row(*row) for row in PAGE_700_LINES]),
    "2": Schedule("520", "c", "SystemName", [page_520_row(*row) for row in PAGE_520_LINES]),
}


def fail(message):
    sys.exit(f"ferc_concept_map: {message}")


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


def manifest_digest(package_id, version, entry, digests):
    def frame(value):
        return len(value).to_bytes(8, "big") + value

    data = MANIFEST_DOMAIN + b"".join(frame(v.encode()) for v in (package_id, version, entry))
    data += len(digests).to_bytes(8, "big")
    for uri in sorted(digests, key=str.encode):
        data += frame(uri.encode()) + digests[uri]
    return hashlib.sha256(data).hexdigest()


def element_names(linkbase, schedule):
    """Line -> the elements FERC places in the schedule's current-year column."""
    column = (schedule.column, "Current", schedule.dimension and f"ferc:{schedule.dimension}Axis")
    names = collections.defaultdict(set)
    for link in ET.fromstring(linkbase).iter(LINK + "referenceLink"):
        concept = {n.get(XLINK + "label"): n.get(XLINK + "href").split("#")[1] for n in link.iter(LINK + "loc")}
        places = collections.defaultdict(list)
        for ref in link.iter(LINK + "reference"):
            places[ref.get(XLINK + "label")].append({part.tag.split("}")[1]: part.text for part in ref})
        for arc in link.iter(LINK + "referenceArc"):
            for at in places[arc.get(XLINK + "to")]:
                here = (at.get("Schedule") or "").startswith(schedule.page + " ")
                if here and (at.get("Column"), at.get("Period"), at.get("Dimension")) == column:
                    names[at["Row"]].add(concept[arc.get(XLINK + "from")])
    return names


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--form", choices=sorted(SCHEDULES), required=True)
    ap.add_argument("--package", type=Path, required=True)
    ap.add_argument("--schemas", type=Path, required=True)
    ap.add_argument("--version", required=True)
    ap.add_argument("--years", type=int, nargs=2, required=True, metavar=("FIRST", "LAST"),
                    help="first and last report year filed on this taxonomy")
    args = ap.parse_args()

    schedule, form = SCHEDULES[args.form], f"form{args.form}"
    package_id, published = f"ferc-{form}-taxonomy", f"form-{args.form}-{args.version}"
    base = f"{FERC}taxonomy/{form}/{args.version}/"
    entry = f"{base}form/{form}/form-{args.form}_{args.version}.xsd"
    core_uri = f"{base}ferc-core_{args.version}.xsd"
    documents = read_documents(args.package, args.schemas, entry)
    digests = {uri: hashlib.sha256(raw).digest() for uri, raw in documents.items()}

    core = ET.fromstring(documents[core_uri])
    namespace = core.get("targetNamespace")
    declared = {e.get("id"): e for e in core.iter(XS + "element")}
    names = element_names(documents[f"{base}ferc-core-ref-form-location_{args.version}_ref.xml"], schedule)

    listing = "".join(f"{digests[uri].hex()}  {uri}\n" for uri in sorted(digests, key=str.encode))
    out = [
        f"# Form {args.form} Page {schedule.page}, current-year column, on FERC's taxonomy {published}.",
        "# Written by scripts/ferc_concept_map.py from FERC's files; do not edit by hand.",
        f"# package_sha256 covers the documents listed in {form}-{args.version}.sha256.",
        "",
        "schema_version = 1",
        f'id = "ferc-{form}-p{schedule.page}-{args.version}"',
        f'package_id = "{package_id}"',
        f'taxonomy_version = "{args.version}"',
        f'entrypoint = "{entry}"',
        f'package_sha256 = "sha256:{manifest_digest(package_id, args.version, entry, digests)}"',
        f'entrypoint_sha256 = "sha256:{digests[entry].hex()}"',
        f'effective_from = "{args.years[0]}-01-01"',
        f'effective_to = "{args.years[1] + 1}-01-01"',
    ]

    def dimension(name):
        axis, domain = f"{name}Axis", f"{name}Domain"
        if declared["ferc_" + axis].get(XBRLDT + "typedDomainRef") != f"#ferc_{domain}":
            fail(f"{axis} does not take a typed {domain} in {published}")
        return f'{{ axis = "{{{namespace}}}{axis}", container = "segment", domain = "{{{namespace}}}{domain}" }}'

    for row in schedule.rows:
        elements = names[row.line.removesuffix(".n")]
        if len(elements) != 1:
            fail(f"line {row.line} has {len(elements)} current-year elements in {published}")
        element = declared.get(next(iter(elements)))
        if element is None:
            fail(f"line {row.line}'s element is not declared in the core schema")
        prefix, _, local = element.get("type").rpartition(":")
        expected, unit = row.declared
        if local != expected:
            fail(f"line {row.line} is declared {local}, which this map has no unit for")
        type_ns = XBRLI if prefix == "xbrli" else "http://www.xbrl.org/dtr/type/numeric"
        kind = element.get(f"{{{XBRLI}}}periodType")
        out += [
            "",
            "[[concepts]]",
            f'id = "f{args.form}.p{schedule.page}.{row.rule}"',
            f'form = "{args.form}"',
            f'page = "{schedule.page}"',
            f'line = "{row.line}"',
            f'column = "{schedule.column}"',
            f'period = "{ {"duration": "annual_duration", "instant": "year_end_instant"}[kind] }"',
            f"required = {str(row.required).lower()}",
            "collected = true",
            f'concept = "{{{namespace}}}{element.get("name")}"',
            f'declared_type = "{{{type_ns}}}{local}"',
            'transform = "decimal"',
            f"unit = {unit}",
            f"dimensions = [{', '.join(map(dimension, row.dimensions))}]",
            'role = "reported"',
            f"attributes = {{ {row.attributes} }}",
            f'authority = "{row.authority}; FERC taxonomy {published}"',
        ]
    (OUT / f"{form}-{args.version}.sha256").write_text(listing)
    (OUT / f"{form}-p{schedule.page}-{args.version}.toml").write_text("\n".join(out) + "\n")
    print(f"{published}: {len(documents)} documents, {len(schedule.rows)} lines")


if __name__ == "__main__":
    main()
