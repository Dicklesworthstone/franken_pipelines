"""Independent synthetic billable tickets on the retained movement in BD-997."""
import hashlib


def exercise(call, base, period, line):
    def ticket(key, qty):
        return dict(ticket_id=key, company_id=base["company_id"], movement_id=base["movement_id"],
                    basis_id=base["basis_id"], quantity_bbl=qty, from_unix_seconds=period[0],
                    until_unix_seconds=period[1],
                    document_sha256=hashlib.sha256(("ticket/" + key).encode()).hexdigest())

    def bill(key, invoice, qty, cents):
        return dict(line(invoice, "1", qty, cents, period), ticket_id=key)

    def batch(lines, tickets):
        return dict(base, schema="fpline.freight-invoices/2", lines=lines, tickets=tickets)

    def check(name, request, predicate, **options):
        def validate(screen):
            data = screen["ticket_screen"]
            rows = data["rows"]
            by_line = {(r["invoice_id"], r["line_id"]): r["ticket_id"] for r in screen["lines"]}
            docs = {t["ticket_id"]: t["document_sha256"] for t in request["tickets"]}
            return (data["ticket_source"] == "caller_unverified"
                    and all(by_line[(r["invoice_id"], r["line_id"])] == r["ticket_id"] for r in request["lines"])
                    and all(r["ticket_sha256"] == docs.get(r["ticket_id"]) for r in rows)
                    and data["ticket_count"] == len(docs)
                    and len(rows) == len(set(by_line.values()) | docs.keys())
                    and sum(r["line_count"] for r in rows) == len(request["lines"])
                    and sum(int(r["billed_microbbl"]) for r in rows) == int(screen["quantity_microbbl"])
                    and sum(int(r["base_transport_cents"]) for r in rows) == int(screen["totals"]["base_transport_cents"])
                    and data["price_above_cents"] == screen["totals"]["above_cents"]
                    and sum(int(r["known_review_cents"]) for r in rows) == int(data["known_review_cents"])
                    == int(data["price_above_cents"]) + int(data["known_volume_above_cents"])
                    and data["complete"] == (data["missing_count"] == 0)
                    and data["review_cents"] == (data["known_review_cents"] if data["complete"] else None)
                    and predicate(data, rows))
        return call(name, request, check=validate, **options)["invoice_screen"]

    pair = [line(inv, "1", "1000000", 141840000, period) for inv in ("A", "B")]
    call("price_only", dict(base, schema="fpline.freight-invoices/1", lines=pair),
         check=lambda s: s["above_count"] == 0 and s["totals"]["above_cents"] == "0")
    repeated = [dict(row, ticket_id="T") for row in pair]
    manifest = [ticket("T", "1000000")]
    request = batch(repeated, manifest)
    result = check("repeated", request, lambda d, rows:
                   d["price_above_cents"] == "0" and d["review_cents"] == "141839999"
                   and d["excess_count"] == 1 and d["known_excess_microbbl"] == "1000000000000"
                   and rows[0]["line_count"] == 2 and rows[0]["status"] == "excess_volume"
                   and rows[0]["split_ceiling_cents"] == "141840001")
    call("inline", request, check=lambda s: s == result, inline=True)
    check("split", batch(repeated, [ticket("T", "2000000")]), lambda d, rows:
          d["review_cents"] == "0" and rows[0]["status"] == "matched")
    tiny = [bill("T", inv, "0.000001", 1) for inv in ("A", "B")]
    check("rounding", batch(tiny, [ticket("T", "0.000002")]), lambda d, rows:
          d["review_cents"] == "0" and rows[0]["split_ceiling_cents"] == "2")
    check("overlap", batch([bill("T", "A", "2000000", 300000000)], manifest), lambda d, rows:
          d["price_above_cents"] == "16320000" and d["known_volume_above_cents"] == "141840000"
          and d["review_cents"] == rows[0]["review_cents"] == "158160000")
    check("discount", batch([bill("T", "A", "2000000", 100000000)], manifest), lambda d, rows:
          d["review_cents"] == "0" and rows[0]["status"] == "excess_volume")
    lines = repeated + [bill(k, k, "200", 28368) for k in ("Z", "C")] + [bill("P", "P", "1", 0)]
    tickets = manifest + [ticket(k, "100") for k in ("Z", "C", "P")] + [ticket("U", "2000000")]
    ranked = check("rank", batch(lines, tickets), lambda d, rows:
                   [r["ticket_id"] for r in rows] == ["T", "C", "Z", "P", "U"]
                   and d["review_cents"] == "141868367" and d["unbilled_microbbl"] == "2000099000000"
                   and d["part_billed_count"] == d["unbilled_count"] == 1
                   and [r["status"] for r in rows[-2:]] == ["part_billed", "unbilled"])
    call("permutation", batch(lines[::-1], tickets[::-1]), check=lambda s:
         s["batch_digest"] != ranked["batch_digest"] and s["ticket_screen"] == ranked["ticket_screen"]
         and s["lines"] == ranked["lines"])
    partial = repeated + [bill("N", "N", "10", 1519)]
    check("missing", batch(partial, manifest), lambda d, rows:
          d["missing_count"] == 1 and d["known_review_cents"] == "141840099"
          and rows[1]["status"] == "missing_ticket" and rows[1]["known_review_cents"] == "100"
          and all(rows[1][k] is None for k in ("review_cents", "volume_above_cents", "split_ceiling_cents",
                                             "excess_microbbl", "unbilled_microbbl", "supported_microbbl")))
    check("no_evidence", batch(repeated, []), lambda d, rows:
          d["missing_count"] == 1 and d["review_cents"] is None and rows[0]["review_cents"] is None)
    check("maximum", batch([bill("missing" + str(i), str(i), "1", 142) for i in range(256)],
                           [ticket(str(i), "1") for i in range(256)]),
          lambda d, rows: len(rows) == 512 and d["unbilled_count"] == d["missing_count"] == 256)

    t = manifest[0]
    for name, edits in [
        ("duplicate_ticket", dict(tickets=manifest + [dict(ticket("other", "1"), ticket_id="T")])),
        ("reused_hash", dict(tickets=manifest + [dict(t, ticket_id="other")])),
        ("invoice_hash", dict(tickets=[dict(t, document_sha256=pair[1]["document_sha256"])])),
        ("zero_hash", dict(tickets=[dict(t, document_sha256="0"*64)])),
        ("carrier", dict(tickets=[dict(t, company_id="other")])),
        ("movement", dict(tickets=[dict(t, movement_id="other")])),
        ("basis", dict(tickets=[dict(t, basis_id="other")])),
        ("interval", dict(tickets=[dict(t, from_unix_seconds=period[0]+1)])),
        ("conflicting_splits", dict(tickets=[], lines=[repeated[0], dict(repeated[1], until_unix_seconds=period[1]-1)])),
        ("unbilled_interval", dict(tickets=[dict(t, ticket_id="U", from_unix_seconds=period[0]-1)])),
        ("unsupported", dict(tickets=[dict(t, rate="1")])),
        ("line_key", dict(lines=pair)),
        ("wrong_version", dict(schema="fpline.freight-invoices/1")),
        ("precision", dict(tickets=[ticket("T", "0.0000001")])),
        ("zero", dict(tickets=[ticket("T", "0")])),
        ("overflow", dict(tickets=[ticket("T", str(2**100))])),
        ("sum_overflow", dict(lines=[bill("T", inv, "1", 2**126) for inv in ("A", "B")])),
        ("oversize", dict(tickets=[ticket(str(i), "1") for i in range(257)])),
    ]:
        call(name, dict(request, **edits), reject=True)
    call("absent_manifest", dict(base, schema=request["schema"], lines=repeated), reject=True)
