"""Closed AP snapshot cases using an independent rational ticket calculation."""
from fractions import Fraction
from math import ceil

import bd_1002

BALANCES = ("paid_cents", "refunded_cents", "credited_cents", "open_cents")


def expected(batch):
    snapshot = batch["settlement"]
    index = {(a["invoice_id"], a["line_id"]): a for a in snapshot["allocations"]}
    rows = []
    for ticket in sorted(batch["tickets"], key=lambda t: t["ticket_id"]):
        key = ticket["ticket_id"]
        lines = [line for line in batch["lines"] if line["ticket_id"] == key]
        gross, net, paid = [], [], []
        for line in lines:
            a = index[line["invoice_id"], line["line_id"]]
            paid.append(int(a["paid_cents"]) - int(a["refunded_cents"]))
            net.append(paid[-1] + int(a["open_cents"]))
            gross.append(int(line["base_transport_cents"]))

        # Maximum covered cents cannot exceed either the sum of covered
        # portions of each line or the ceiling of the supported extension
        # plus split rounding. Price is 125 cents/bbl in this retained case.
        cap = ceil(Fraction(ticket["quantity_bbl"]) * 125) + max(0, len(lines) - 1)
        bounds = [ceil(Fraction(line["quantity_bbl"]) * 125) for line in lines]

        def flag(charges):
            covered = sum(min(charge, bound) for charge, bound in zip(charges, bounds))
            return sum(charges) - min(covered, cap)

        original, remaining, cash = map(flag, (gross, net, paid))
        rows.append(dict(ticket_id=key, gross_review_cents=str(original),
                         relieved_review_cents=str(original - remaining),
                         remaining_review_cents=str(remaining), paid_review_cents=str(cash),
                         open_review_cents=str(remaining - cash)))

    def priority(field):
        ranked = sorted(rows, key=lambda r: (-int(r[field]), r["ticket_id"]))
        return [r["ticket_id"] for r in ranked if int(r[field]) > 0]

    totals = {k: str(sum(int(r[k]) for r in rows)) for k in rows[0] if k != "ticket_id"}
    controls = {k: v for k, v in snapshot.items() if k != "allocations"}
    return dict(**controls, statement_source="caller_unverified", rows=rows, totals=totals,
                paid_priority=priority("paid_review_cents"), open_priority=priority("open_review_cents"))


def cases(base, period, line, pin):
    request = dict(base, schema="fpline.freight-invoices/5", rate_reference=pin)

    def ticket(key, qty="1000000"):
        return dict(ticket_id=key, company_id=base["company_id"], movement_id=base["movement_id"],
                    basis_id=base["basis_id"], quantity_bbl=qty, from_unix_seconds=period[0],
                    until_unix_seconds=period[1], document_sha256=bd_1002.digest(["ticket", key]))

    def entry(key, charge, paid=0, refund=0, credit=0, suffix="1", qty="1000000", invoice=None):
        item = dict(line(invoice or "inv-" + key, suffix, qty, charge, period), ticket_id=key)
        ap = {k: item[k] for k in ("invoice_id", "line_id", "document_sha256")}
        ap.update(allocation_id=ap["invoice_id"] + "-" + suffix, paid_cents=str(paid),
                  refunded_cents=str(refund), credited_cents=str(credit),
                  open_cents=str(charge - paid - credit))
        return item, ap

    def statement(allocations):
        totals = {k: str(sum(int(a[k]) for a in allocations)) for k in BALANCES}
        return dict(**totals, statement_sha256=bd_1002.digest(["AP", allocations]),
                    as_of_unix_seconds=period[1], allocation_count=len(allocations), allocations=allocations)

    def batch(*entries, tickets=None):
        lines = [item for item, _ in entries]
        if tickets is None:
            tickets = [ticket(k) for k in sorted({item["ticket_id"] for item in lines})]
        return dict(request, tickets=tickets, lines=lines, registers=bd_1002.controls(period, tickets, lines),
                    settlement=statement([a for _, a in entries]))

    full = 140_000_000
    paid = entry("A", full, full)
    unpaid = entry("B", full)
    mixed = entry("C", full, 135_000_000, 1_000_000, 2_000_000)
    normal = entry("D", 125_000_000, 125_000_000)
    duplicate = entry("D", 125_000_000, 50_000_000, 10_000_000, 25_000_000, invoice="second")
    rank = batch(paid, unpaid, mixed, normal, duplicate,
                 tickets=[ticket(k) for k in ("D", "B", "A", "C", "U")])
    yield "unpaid", batch(unpaid)
    yield "paid", batch(paid)
    yield "mixed", batch(mixed)
    yield "full_credit", batch(entry("A", full, credit=full))
    yield "full_refund", batch(entry("B", full, full, full))
    yield "offsets", batch(paid, entry("B", full, credit=full))
    yield "duplicate", batch(normal, duplicate)
    yield "repeated_cash", batch(normal, entry("D", 125_000_000, 125_000_000, invoice="again"))
    yield "split", batch(entry("A", 90_000_000, 80_000_000, qty="500000"),
                         entry("A", 50_000_000, credit=50_000_000, qty="500000", suffix="2"))
    yield "rounding", batch(*(entry("A", 1, 1, qty="0.000001", suffix=str(i)) for i in range(3)),
                            tickets=[ticket("A", "0.000002")])
    yield "rank", rank
    yield "tie", batch(unpaid, paid, entry("Y", full, full), entry("X", full))
    ap = rank["settlement"]
    yield "permuted", dict(rank, lines=rank["lines"][::-1], tickets=rank["tickets"][::-1],
                           settlement=dict(ap, allocations=ap["allocations"][1:] + ap["allocations"][:1]))
    yield "inline", rank
    yield "maximum", batch(*(entry(str(i), full, i * 500_000) for i in range(256)))

    def change(**fields):
        return dict(rank, settlement=dict(ap, **fields))

    rows = ap["allocations"]

    def amend(**fields):
        return dict(rank, settlement=statement([dict(rows[0], **fields)] + rows[1:]))

    yield "missing_snapshot", {k: v for k, v in rank.items() if k != "settlement"}
    yield "no_lines", batch(tickets=[ticket("A")])
    yield "missing_line", dict(rank, settlement=statement(rows[1:]))
    yield "duplicate_id", amend(allocation_id=rows[1]["allocation_id"])
    yield "duplicate_key", amend(invoice_id=rows[1]["invoice_id"], document_sha256=rows[1]["document_sha256"])
    yield "wrong_invoice", amend(invoice_id="other")
    yield "wrong_line", amend(line_id="other")
    yield "wrong_document", amend(document_sha256="a"*64)
    yield "bad_id", amend(allocation_id="")
    yield "bad_hash", change(statement_sha256="0"*64)
    yield "reuse_register", change(statement_sha256=rank["registers"]["invoice_register_sha256"])
    yield "reuse_ticket", change(statement_sha256=rank["tickets"][0]["document_sha256"])
    yield "reuse_invoice", change(statement_sha256=rows[0]["document_sha256"])
    yield "stale_statement", change(as_of_unix_seconds=period[1]-1)
    yield "bad_count", change(allocation_count=len(rows)+1)
    for k in BALANCES:
        yield k.split("_")[0] + "_total", change(**{k: str(int(ap[k])+1)})
    yield "excess_refund", amend(refunded_cents=str(full+1))
    yield "imbalance", amend(paid_cents=str(full-1))
    yield "wrong_split", change(allocations=[dict(rows[0], paid_cents=str(full-1)),
                                             dict(rows[1], paid_cents="1")] + rows[2:])
    yield "negative", amend(refunded_cents="-1")
    yield "noncanonical", amend(open_cents="00")
    yield "overflow", amend(open_cents=str(2**127-1))
    yield "extra", amend(assume_paid=True)
    yield "stale", dict(rank, calculation_digest="0"*64)
    yield "wrong_rate", dict(rank, rate_reference=dict(pin, component="other"))
    missing = rank["tickets"][1:]
    yield "missing_ticket", dict(rank, tickets=missing, registers=bd_1002.controls(period, missing, rank["lines"]))
    yield "old_version", dict(rank, schema="fpline.freight-invoices/4")


ACCEPTED = {"unpaid", "paid", "mixed", "full_credit", "full_refund", "offsets", "duplicate",
            "repeated_cash", "split", "rounding", "rank", "tie", "permuted", "inline", "maximum"}


def exercise(call, base, period, line, source):
    current, = [r["selection"] for r in source["legal_inputs"] if r["role"] == "proposed_rate"]
    payload = current["segments"][0]["legal_fact"]["payload"]
    pin = dict(selection_digest=current["fingerprint"], schedule=payload["schedule"], component=payload["component"])
    for name, batch in cases(base, period, line, pin):
        if name not in ACCEPTED:
            call(name, batch, reject=True)
            continue
        wanted = expected(batch)
        revenue = bd_1002.expected(batch)

        def matches(screen):
            return (screen["settlement_screen"] == wanted and screen["revenue_screen"] == revenue
                    and screen["rate_screen"]["review_cents"] == wanted["totals"]["gross_review_cents"]
                    and screen["rate_screen"]["rate_reference"] == pin
                    and screen["rate_screen"]["rate_units_per_bbl"] == "12500"
                    and screen["ticket_screen"]["complete"])

        call(name, batch, inline=name == "inline", check=matches)
