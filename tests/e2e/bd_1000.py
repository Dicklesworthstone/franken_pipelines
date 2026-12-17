"""Exercise the current component from a retained synthetic eTariff selection."""
from fractions import Fraction
import hashlib
from math import ceil, floor


def expected(lines, tickets, rate):
    """Recompute directly from decimal barrels and rational cents, per ticket."""
    rows = []
    totals = {}
    for item in lines:
        raw = Fraction(item["quantity_bbl"]) * rate
        paid = int(item["base_transport_cents"])
        above = max(0, paid - ceil(raw))
        rows.append(dict(invoice_id=item["invoice_id"], line_id=item["line_id"],
                         rate_floor_cents=str(floor(raw)), rate_ceil_cents=str(ceil(raw)),
                         above_cents=str(above), below_cents=str(max(0, floor(raw) - paid))))
        if tickets is not None:
            group = totals.setdefault(item["ticket_id"], [0, 0, 0])
            group[0] += paid
            group[1] += above
            group[2] += 1
    rows.sort(key=lambda r: (-int(r["above_cents"]), r["invoice_id"], r["line_id"]))
    if tickets is None:
        return rows, None, sum(int(r["above_cents"]) for r in rows)
    caps = {t["ticket_id"]: ceil(Fraction(t["quantity_bbl"]) * rate) for t in tickets}
    groups = {}
    for key in caps.keys() | totals.keys():
        paid, price, count = totals.get(key, [0, 0, 0])
        if key in caps:
            known = max(price, paid - caps[key] - max(count - 1, 0))
            volume = str(known - price)
        else:
            known, volume = price, None
        groups[key] = dict(ticket_id=key, price_above_cents=str(price),
                           volume_above_cents=volume, known_review_cents=str(known))
    return rows, groups, sum(int(g["known_review_cents"]) for g in groups.values())


def exercise(call, base, period, line, source):
    selections = {r["role"]: r["selection"] for r in source["legal_inputs"]}
    current = selections["proposed_rate"]
    payload = current["segments"][0]["legal_fact"]["payload"]
    pin = dict(selection_digest=current["fingerprint"], schedule=payload["schedule"], component=payload["component"])
    request = dict(base, schema="fpline.freight-invoices/3", rate_reference=pin)

    def ticket(key, quantity):
        return dict(ticket_id=key, company_id=base["company_id"], movement_id=base["movement_id"],
                    basis_id=base["basis_id"], quantity_bbl=quantity, from_unix_seconds=period[0],
                    until_unix_seconds=period[1],
                    document_sha256=hashlib.sha256(("ticket/" + key).encode()).hexdigest())

    def compare(name, batch, **options):
        lines, tickets = batch["lines"], batch.get("tickets")
        rows, groups, known = expected(lines, tickets, Fraction(125))
        _, old, previous = expected(lines, tickets, Fraction("141.84"))
        ranked = None
        scope = "price_only"
        if groups is not None:
            scope = "tickets_complete"
            for key, row in groups.items():
                delta = int(row["known_review_cents"]) - int(old[key]["known_review_cents"])
                row["additional_review_cents"] = str(delta)
                if row["volume_above_cents"] is None:
                    scope = "tickets_incomplete"
            ranked = sorted(groups.values(), key=lambda g: (-int(g["known_review_cents"]), g["ticket_id"]))

        def matches(screen):
            rate = screen["rate_screen"]
            before = screen["totals"]["above_cents"] if old is None else screen["ticket_screen"]["known_review_cents"]
            return (before == str(previous) and rate["rate_units_per_bbl"] == "12500"
                    and rate["rate_reference"] == pin and rate["scope"] == scope
                    and rate["lines"] == rows and rate["tickets"] == ranked
                    and int(rate["above_cents"]) == sum(int(r["above_cents"]) for r in rows)
                    and int(rate["below_cents"]) == sum(int(r["below_cents"]) for r in rows)
                    and rate["known_review_cents"] == str(known)
                    and rate["additional_review_cents"] == str(known - previous)
                    and rate["review_cents"] == (None if scope == "tickets_incomplete" else str(known)))

        return call(name, batch, check=matches, **options)["invoice_screen"]

    single = line("A", "1", "1000000", 140000000, period)
    call("ceiling_only", dict(base, schema="fpline.freight-invoices/1", lines=[single]),
         check=lambda s: s["totals"]["above_cents"] == "0" and "rate_screen" not in s)
    batch = dict(request, lines=[single, line("B", "1", "1000000", 100000000, period),
                                 line("C", "1", "1.5", 189, period)])
    compare("component", batch)
    compare("inline", batch, inline=True)
    compare("permutation", dict(batch, lines=batch["lines"][::-1]))
    tiny = [dict(line("X", str(i), "0.000001", 1, period), ticket_id="X") for i in range(3)]
    compare("split_rounding", dict(request, lines=tiny, tickets=[ticket("X", "0.000003")]))
    double = dict(line("B", "1", "2000000", 300000000, period), ticket_id="T")
    manifest = [ticket("T", "1000000")]
    compare("overlap", dict(request, lines=[double], tickets=manifest))
    pair = [dict(line(inv, "1", "1000000", 140000000, period), ticket_id="T") for inv in ("A", "B")]
    compare("duplicates", dict(request, lines=pair, tickets=manifest))
    splits = pair + [dict(line(key, "1", "100", 13000, period), ticket_id=key) for key in ("Z", "C")]
    full = manifest + [ticket(key, "100") for key in ("Z", "C", "U")]
    compare("rank", dict(request, lines=splits, tickets=full))
    compare("ticket_permutation", dict(request, lines=splits[::-1], tickets=full[::-1]))
    compare("missing", dict(request, lines=splits, tickets=manifest))
    compare("no_evidence", dict(request, lines=splits, tickets=[]))
    compare("maximum", dict(request, lines=[dict(single, line_id=str(i)) for i in range(256)]))
    for name, change in [
        ("prior_selection", dict(selection_digest=selections["prior_filed_rate"]["fingerprint"])),
        ("schedule", dict(schedule="different")),
        ("component_mismatch", dict(component="other")),
        ("override", dict(rate_units_per_bbl="1")),
    ]:
        call(name, dict(batch, rate_reference=dict(pin, **change)), reject=True)
    call("unbound", dict(base, schema=request["schema"], lines=[single]), reject=True)
    call("wrong_version", dict(batch, schema="fpline.freight-invoices/1"), reject=True)
    call("stale", dict(batch, calculation_digest="1" * 64), reject=True)
    call("missing_ticket_id", dict(batch, tickets=manifest), reject=True)
    call("unexpected_ticket_id", dict(request, lines=pair), reject=True)
