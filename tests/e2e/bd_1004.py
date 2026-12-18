"""Exercise raw CSV files through fpline with a separate canonical batch oracle."""
import copy
import csv
import hashlib
import io
import json

import bd_1002
import bd_1003

CONTROL = "--freight-controls-file"
TICKETS = "--freight-tickets-csv"
LINES = "--freight-lines-csv"
AP = "--freight-payables-csv"
LINE_FIELDS = ("ticket_id", "invoice_id", "line_id", "document_sha256", "from_unix_seconds",
               "until_unix_seconds", "quantity_bbl", "base_transport_cents")


def dump(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()


def raw_export(fields, rows, dollars):
    # Real quoted CSV with a UTF-8 BOM, noncanonical order, and an unselected
    # private field. Money comes from the independent integer fixture.
    names = {}
    for field in reversed(fields):
        target = field[:-6] + "_usd" if dollars and field.endswith("_cents") else field
        names[target] = "Export, " + target.replace("_", " ")
    buf = io.StringIO(newline="")
    writer = csv.writer(buf, lineterminator="\r\n")
    writer.writerow(["Notes", *names.values()])
    for row in rows:
        values = []
        for key in reversed(fields):
            v = row[key]
            if dollars and key.endswith("_cents"):
                v = f"{int(v)//100:,}.{int(v)%100:02d}"
            values.append(v)
        writer.writerow(['PRIVATE_MEMO, "quoted"\r\nline 2', *values])
    return names, buf.getvalue().encode("utf-8-sig")


def export(original, dollars=True):
    batch = copy.deepcopy(original)
    controls = copy.deepcopy(original)
    cols = controls["csv_columns"] = {}
    files = {}
    tickets = controls.pop("tickets")
    cols["tickets"], files[TICKETS] = raw_export(tuple(tickets[0]), tickets, dollars)
    cols["lines"], files[LINES] = raw_export(LINE_FIELDS, controls.pop("lines"), dollars)
    if "settlement" in controls:
        rows = controls["settlement"].pop("allocations")
        cols["allocations"], files[AP] = raw_export(tuple(rows[0]), rows, dollars)
    for flag, section, field in [(TICKETS, "registers", "ticket_register_sha256"),
                                 (LINES, "registers", "invoice_register_sha256"),
                                 (AP, "settlement", "statement_sha256")]:
        if flag in files:
            sha = hashlib.sha256(files[flag]).hexdigest()
            batch[section][field] = controls[section][field] = sha
    files[CONTROL] = dump(controls)
    return batch, files


def examples(base, period, line, pin):
    ap = dict(bd_1003.cases(base, period, line, pin))
    closed = dict(bd_1002.cases(base, period, line, pin))
    padded = copy.deepcopy(ap["mixed"])
    for row in [*padded["lines"], *padded["settlement"]["allocations"]]:
        row.update(invoice_id="000051", line_id="0010")
    padded["tickets"][0]["ticket_id"] = padded["lines"][0]["ticket_id"] = "0009"
    return {"payable_csv": export(ap["rank"], False), "decimal_csv": export(ap["mixed"]),
            "leading_zero": export(padded), "duplicate_csv": export(ap["duplicate"]),
            "empty_csv": export(closed["no_invoices"]), "maximum_csv": export(ap["maximum"])}


def invalid_cases(files, empty):
    # Mutate original bytes under the previous pins, including a one-cent edit.
    for key, name in [(TICKETS, "ticket_tamper"), (LINES, "line_tamper"), (AP, "ap_tamper")]:
        changed = files[key].replace(b"1,400,000.00", b"1,400,000.01") if key == LINES else files[key] + b"\n"
        if changed == files[key]:
            raise ValueError("tamper case had no effect")
        yield name, list({**files, key: changed}.items())
    yield "mixed_mode", [*files.items(), ("--invoice-batch-file", b"{}")]
    yield "duplicate_option", [*files.items(), (LINES, files[LINES])]
    for key, name in [(AP, "missing_payables"), (TICKETS, "missing_tickets"),
                      (LINES, "missing_lines"), (CONTROL, "missing_controls")]:
        yield name, [(k, v) for k, v in files.items() if k != key]
    yield "unexpected_payables", [*empty.items(), (AP, files[AP])]
    controls = json.loads(files[CONTROL])
    mapping = controls["csv_columns"]["lines"]
    mapping["ticket_id"] = mapping["line_id"]
    yield "bad_mapping", list({**files, CONTROL: dump(controls)}.items())
    # Pin the malformed source itself so SHA verification cannot hide a parser defect.
    raw = files[LINES]
    for name, changed in [
        ("ambiguous_heading", raw.replace(b"Export, ticket id", b"Export, line id")),
        ("malformed_row", raw + b'"unfinished'),
        ("bad_usd", raw.replace(b"1,400,000.00", b"1,40,000.00")),
        ("fractional_cent", raw.replace(b"1,400,000.00", b"1,400,000.001")),
        ("missing_column", raw.replace(b"Export, ticket id", b"unmapped")),
        ("invalid_utf8", raw + b"\xff"),
        ("too_many", raw + raw.split(b"\r\n", 1)[1]*256),
        ("oversized_file", raw + b"z"*1048576),
    ]:
        if raw == changed:
            raise ValueError("malformed source case had no effect")
        controls = json.loads(files[CONTROL])
        controls["registers"]["invoice_register_sha256"] = hashlib.sha256(changed).hexdigest()
        yield name, list({**files, CONTROL: dump(controls), LINES: changed}.items())


def exercise(call, base, period, line, source):
    current, = [r["selection"] for r in source["legal_inputs"] if r["role"] == "proposed_rate"]
    payload = current["segments"][0]["legal_fact"]["payload"]
    pin = dict(selection_digest=current["fingerprint"], schedule=payload["schedule"], component=payload["component"])
    cases = examples(base, period, line, pin)
    ranked = cases["payable_csv"][0]
    reference = call("json_reference", ranked,
                     check=lambda s: s["settlement_screen"] == bd_1003.expected(ranked))
    for name, (batch, files) in cases.items():
        def matches(screen):
            if name == "payable_csv" and screen != reference["invoice_screen"]:
                return False
            if screen["revenue_screen"] != bd_1002.expected(batch):
                return False
            if "settlement" not in batch:
                return screen["revenue_screen"]["gap_cents"] == "125000000"
            if screen["settlement_screen"] != bd_1003.expected(batch):
                return False
            totals = screen["settlement_screen"]["totals"]
            if name == "duplicate_csv":
                return totals["open_review_cents"] == "50000000" and totals["paid_review_cents"] == "39999999"
            if name in ("decimal_csv", "leading_zero"):
                return totals["open_review_cents"] == "3000000" and totals["paid_review_cents"] == "9000000"
            return totals["gross_review_cents"] == screen["rate_screen"]["review_cents"]

        call(name, batch, exports=list(files.items()), check=matches)
    batch, files = cases["decimal_csv"]
    for name, exports in invalid_cases(files, cases["empty_csv"][1]):
        call(name, batch, exports=exports, invalid=True)
    for name, section, key, value in [("stale", None, "calculation_digest", "0"*64),
                                      ("wrong_totals", "registers", "base_transport_cents", "1"),
                                      ("ap_imbalance", "settlement", "paid_cents", "1"),
                                      ("zero_mismatch", "registers", "line_count", 1)]:
        source_batch, original = cases["empty_csv" if name == "zero_mismatch" else "decimal_csv"]
        controls = json.loads(original[CONTROL])
        (controls[section] if section else controls)[key] = value
        call(name, source_batch, exports=list({**original, CONTROL: dump(controls)}.items()), reject=True)
