"""Freight revenue controls and an independent exact-decimal ticket valuation."""
from fractions import Fraction
from hashlib import sha256
import json
from math import floor

import bd_1000


def digest(records):
    return sha256(json.dumps(records, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def barrels(rows):
    micro = sum(Fraction(row["quantity_bbl"]) for row in rows) * 1_000_000
    if int(micro) != micro:
        raise ValueError("fractional microbarrel")
    return f"{int(micro)//1000000}.{int(micro)%1000000:06d}"


def controls(period, tickets, lines):
    return dict(from_unix_seconds=period[0], until_unix_seconds=period[1],
                ticket_register_sha256=digest(tickets), invoice_register_sha256=digest(lines),
                ticket_count=len(tickets), ticket_quantity_bbl=barrels(tickets),
                line_count=len(lines), billed_quantity_bbl=barrels(lines),
                base_transport_cents=str(sum(int(r["base_transport_cents"]) for r in lines)))


def expected(batch):
    """Apply actual ticket charges as a credit against each benchmark in order."""
    rows = []
    rate_gap = unbilled = conflicts = 0
    rate = Fraction("125.00")
    for t in batch["tickets"]:
        key = t["ticket_id"]
        splits = [r for r in batch["lines"] if r["ticket_id"] == key]
        charges = sum(int(r["base_transport_cents"]) for r in splits)
        remaining = Fraction(t["quantity_bbl"]) - sum(Fraction(r["quantity_bbl"]) for r in splits)
        if remaining < 0:
            conflicts += 1
            rows.append(dict(ticket_id=key, reason="excess_volume", billed_floor_cents=None,
                             unbilled_floor_cents=None, billed_rate_gap_cents=None, unbilled_gap_cents=None,
                             gap_cents=None))
            continue
        billed = sum(floor(Fraction(r["quantity_bbl"]) * rate) for r in splits)
        residual = floor(remaining * rate)
        rate_missing = billed - min(charges, billed)
        credit = charges - min(charges, billed)
        unbilled_missing = residual - min(credit, residual)
        reason = "billed_rate" if rate_missing else "no_gap"
        if unbilled_missing:
            reason = "rate_and_volume" if rate_missing else "partial_volume" if splits else "unbilled"
        rate_gap += rate_missing
        unbilled += unbilled_missing
        rows.append(dict(ticket_id=key, reason=reason, billed_floor_cents=str(billed),
                         unbilled_floor_cents=str(residual), billed_rate_gap_cents=str(rate_missing),
                         unbilled_gap_cents=str(unbilled_missing), gap_cents=str(rate_missing+unbilled_missing)))
    rows.sort(key=lambda r: (-int(r["gap_cents"] or "-1"), r["ticket_id"]))
    return dict(registers=batch["registers"], register_source="caller_unverified", complete=conflicts == 0,
                conflict_count=conflicts, known_billed_rate_gap_cents=str(rate_gap),
                known_unbilled_gap_cents=str(unbilled), known_gap_cents=str(rate_gap+unbilled),
                gap_cents=None if conflicts else str(rate_gap+unbilled), rows=rows)


def cases(base, period, line, pin):
    request = dict(base, schema="fpline.freight-invoices/4", rate_reference=pin)

    def ticket(key, qty="1000000"):
        return dict(ticket_id=key, company_id=base["company_id"], movement_id=base["movement_id"],
                    basis_id=base["basis_id"], quantity_bbl=qty, from_unix_seconds=period[0],
                    until_unix_seconds=period[1], document_sha256=digest(["ticket", key]))

    def bill(key, qty, cents, suffix="1"):
        return dict(line("invoice-" + key, suffix, qty, cents, period), ticket_id=key)

    def closed(tickets, lines):
        return dict(request, tickets=tickets, lines=lines, registers=controls(period, tickets, lines))

    one = [ticket("A")]
    partial = bill("A", "600000", 75000000)
    split = [bill("A", "0.004", 0, str(i)) for i in range(3)]
    pair = [ticket("A"), ticket("B")]
    high = bill("A", "600000", 125000000)
    tickets = [ticket(x) for x in ("A", "B", "X", "Y", "Z")]
    lines = [partial, bill("Z", "800000", 90000000), bill("Y", "1000000", 125000000)]
    rank = closed(tickets, lines)
    yield "no_invoices", closed(one, [])
    yield "partial", closed(one, [partial])
    yield "rate_short", closed(one, [bill("A", "1000000", 100000000)])
    yield "combined", closed(one, [bill("A", "600000", 70000000)])
    yield "higher_partial", closed(one, [bill("A", "600000", 80000000)])
    yield "covered", closed(one, [high])
    yield "split_rounding", closed([ticket("A", "0.012")], split)
    yield "offsets", closed(pair, [bill("A", "1000000", 250000000)])
    yield "excess", closed(pair, [partial, bill("A", "600000", 50000000, "2")])
    yield "rank", rank
    yield "permutation", dict(rank, tickets=tickets[::-1], lines=lines[::-1])
    yield "inline", rank
    yield "maximum", closed([ticket(str(i)) for i in range(256)],
                            [bill(str(i), "0.000001", 0) for i in range(256)])

    def change(**updates):
        return dict(rank, registers=dict(rank["registers"], **updates))

    def without(field):
        return {k: v for k, v in rank.items() if k != field}

    yield "missing_registers", without("registers")
    yield "empty_tickets", closed([], [])
    yield "unmatched", closed(one, [dict(partial, ticket_id="B")])
    yield "line_count", change(line_count=0)
    yield "ticket_count", change(ticket_count=4)
    yield "ticket_volume", change(ticket_quantity_bbl="4999999.999999")
    yield "billed_volume", change(billed_quantity_bbl="2400000.000001")
    yield "freight_cents", change(base_transport_cents="290000001")
    yield "duplicate_ticket", closed(one*2, [partial])
    yield "duplicate_line", closed(one, [partial, partial])
    yield "hash_reuse", change(ticket_register_sha256=rank["registers"]["invoice_register_sha256"])
    yield "bad_hash", change(invoice_register_sha256="0"*64)
    yield "wrong_window", change(until_unix_seconds=period[1]+1)
    yield "late_ticket", change(until_unix_seconds=period[1]-1)
    yield "stale", dict(rank, calculation_digest="0"*64)
    yield "override", change(rate_units_per_bbl="12500")
    yield "bad_component", dict(rank, rate_reference=dict(pin, component="other"))
    yield "bad_quantity", change(ticket_quantity_bbl="5000000.0000001")
    yield "missing_rate", without("rate_reference")
    yield "old_version", dict(rank, schema="fpline.freight-invoices/3")
    yield "v3_empty", dict(request, schema="fpline.freight-invoices/3", lines=[], tickets=one)
    yield "overflow", closed([ticket("A",str(2**125))], [])


def exercise(call, base, period, line, source):
    current, = [r["selection"] for r in source["legal_inputs"] if r["role"] == "proposed_rate"]
    payload = current["segments"][0]["legal_fact"]["payload"]
    pin = dict(selection_digest=current["fingerprint"], schedule=payload["schedule"], component=payload["component"])
    for name, batch in cases(base, period, line, pin):
        if name not in {"no_invoices", "partial", "rate_short", "combined", "higher_partial",
                        "covered", "split_rounding", "offsets", "excess", "rank", "permutation", "inline", "maximum"}:
            call(name, batch, reject=True)
            continue
        wanted = expected(batch)
        _, _, review = bd_1000.expected(batch["lines"], batch["tickets"], Fraction(125))

        def matches(screen):
            return (screen["revenue_screen"] == wanted and screen["ticket_screen"]["complete"]
                    and screen["rate_screen"]["rate_reference"] == pin
                    and screen["rate_screen"]["rate_units_per_bbl"] == "12500"
                    and screen["rate_screen"]["review_cents"] == str(review))

        call(name, batch, inline=name == "inline", check=matches)
