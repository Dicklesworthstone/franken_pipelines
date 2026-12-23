"""BD-1007. Independent synthetic Trench cuts and exact split/merge oracle."""
from copy import deepcopy
from fractions import Fraction as F
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time
import cargo_parent
import testlog_v1 as tl
from bd142_books import FIXTURE, PIN, approve

ROOT = Path.cwd()
WORLD = "sim.w7kq2ma.3e81c0d9"
DIM = dict(world=WORLD, book="BOOK1", unit="Dth", basis="dry1")
ZONE = b"America/Chicago"
TZ_FILE = "c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05"
TZ = tl.blake3_hex(b"fpline.time.tzsnapshot/1\0" + struct.pack("<I", 5) + b"2026c"
                   + struct.pack("<II", 1, len(ZONE)) + ZONE + bytes.fromhex(TZ_FILE))


def check(ok, what):
    if not ok:
        raise ValueError(what)


def h(s):
    return tl.blake3_hex(s.encode())


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def frame(kind, version, body):
    # Independent little-endian FPLN and reflected Castagnoli checksum.
    crc = 0xffffffff
    for byte in body:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82f63b78 if crc & 1 else 0)
    return (b"FPLN" + struct.pack("<HHI", kind, version, len(body))
            + body + struct.pack("<I", crc ^ 0xffffffff))


def counts(units, scale):
    ticks = F(units) * 10**scale
    check(ticks.denominator == 1, "inexact test measurement")
    return ticks.numerator


def meter_root(point, n, units, scale=2, claim=None):
    """Independent single-leaf FMT-CAS-1 commitment to the writer's bytes."""
    ident = claim or f"clm_{point}_{n}"
    raw = (f"fpline.meas.evidence/1|claim={ident}|point={point}|day=2026-03-07|v={n-1}"
           f"|qty={counts(units, scale)}e-{scale}:Dth:dry1").encode()
    return tl.blake3_hex(b"fpline.cas.v1.leaf\0" + struct.pack("<II", 0, len(raw))
                         + bytes.fromhex(tl.blake3_hex(raw)))


def measurement(point, n, units, root=None, scale=2, claim=None):
    def block(data):
        return struct.pack("<I", len(data)) + data
    qty = frame(1, 1, counts(units, scale).to_bytes(16, "little", signed=True) + bytes([scale]*3)
                + b"\3\0Dth\4\0dry1\0")
    fields = b"".join(block(s.encode()) for s in [claim or f"clm_{point}_{n}", point, "2026-03-07"])
    predecessor = b"\0" if n == 1 else b"\1" + struct.pack("<I", n - 2)
    reason = b"\0" if n == 1 else b"\1" + block(b"revised")
    body = (fields + struct.pack("<I", n - 1) + predecessor + block(qty) + b"\0"
            + bytes.fromhex(root or meter_root(point, n, units, scale, claim)) + reason)
    return tl.blake3_hex(frame(0xA201, 2, body))


def anchor(n, serial=None):
    # FMT-ANCHOR-1 in ContextId order, independently of the service.
    serial = n if serial is None else serial
    body = (f"fpline.anchor/1\nid=anc_{serial:016d}\ncommit_head={h(f'head{n}')}\nreg_epoch=1\n"
            f"schema_epoch=1\npolicy_epoch=1\ntz={TZ}\nstack_lock={h('synthetic-stack')}\n"
            f"code_rev=BD-1007\nrecord_time={1773000000 + 86400 * n}:0\n")
    for context in ("CELL-POST", "CELL-MEAS"):
        body += f"ctx:{context}={n}:{h(context + str(n))}\n"
    return h(body)


def revision(n, predecessor, fractional=False):
    # Separate meter and invoice control totals. The 10 Dth original becomes
    # 8 Dth after a later correction. Each agreement uses both measurements.
    supply, demand, matrix = (([6, 4], [5, 5], [[4, 2], [1, 3]]) if n == 1
                              else ([5, 3], [4, 4], [[3, 2], [1, 2]]))
    if fractional:
        supply, demand, matrix = (
            ([F("6.25"), F("3.75")], [5, 5], [[F("4.25"), 2], [F("0.75"), 3]]) if n == 1 else
            ([F("5.25"), F("2.75")], [F("3.999"), F("4.001")],
             [[F("3.25"), 2], [F("0.749"), F("2.001")]]))
    check([sum(r) for r in matrix] == supply and [sum(c) for c in zip(*matrix)] == demand, "balance")
    scope = dict(DIM, fork="fork1", action="compressor", arm="intervention", asset="C1", boundary="north",
                 day="2026-03-07", start="1772895600", end="1772978400", zone=ZONE.decode(),
                 calendar="CAL-NAESB-CCT", tz=TZ)
    sources, destinations, links, paths = [], [], [], []
    for i, meter in enumerate("MN"):
        origin = "observed" if not i else ("estimated" if n == 1 else "derived")
        scale = 3 if fractional and meter == "N" else 2
        root = meter_root(meter, n, supply[i], scale)
        pin = measurement(meter, n, supply[i], root, scale)
        sources.append(dict(DIM, id=meter, recorded=str(n), revision=str(n), dth=str(supply[i]),
                            content=pin, cas=root, origin=origin,
                            uncertainty="meter" if not i else "interval"))
        for j, dest in enumerate("AB"):
            amount = str(matrix[i][j])
            links.append(dict(basis="dry1", dth=amount, **{"from": meter, "to": dest}))
            partial = n == 2 and dest == "B"
            paths.append([meter, origin, pin, dest, "firm" + dest, "fuel" + dest, amount,
                          h(f"paper{dest}{n}"), h(f"out{dest}{n}"),
                          "absent" if partial else h(f"post{dest}{n}"),
                          "absent" if partial else h(f"cert{dest}{n}"),
                          "entry/pending" if partial else "complete"])
    for j, dest in enumerate("AB"):
        pending = n == 2 and dest == "B"
        destinations.append(dict(DIM, id=dest, recorded=str(n), agreement="firm" + dest, tracker="fuel" + dest,
                                 dth=str(demand[j]), effective="2026-03-07", until="2026-03-08",
                                 clause=h("term" + dest), price=h("index"), approval=h("approval" + dest),
                                 workpaper=h(f"paper{dest}{n}"), outbox=h(f"out{dest}{n}"),
                                 entry=None if pending else h(f"post{dest}{n}"),
                                 certificate=None if pending else h(f"cert{dest}{n}"),
                                 missing=dict(at="entry", reason="pending") if pending else None))
    packet = dict(schema="fpline.decision-evidence/1", scope=scope, anchor=anchor(n), predecessor=predecessor,
                  sources=sources, destinations=destinations, links=links)
    answer = dict(digest=tl.blake3_hex(encode(packet)), anchor=anchor(n), previous=predecessor or "start",
                  restricted=True, ceiling="Uncalibrated", forward=paths, backward=sorted(paths, key=lambda p: (p[3], p[0])))
    return packet, answer


def service_packets(first, second, fractional=False):
    """Predict four real writer frames independently of the daemon's clock."""
    packets = deepcopy([first, second])
    for i, packet in enumerate(packets):
        # Each pair of measurements is followed by a physical close, which
        # advances both the measurement log and the close obligation.
        for row in [packet["scope"], *packet["sources"], *packet["destinations"]]:
            row["world"] = "sho.deplocal.1"
        packet.update(anchor=None, predecessor=None)
        for j, row in enumerate(packet["sources"]):
            point, units = row["id"], F(row["dth"])
            scale = 3 if fractional and point == "N" else 2
            check(row["cas"] == meter_root(point, i+1, units, scale), "retained meter root")
            check(row["content"] == measurement(point, i+1, units, scale=scale), "retained frame")
            row["recorded"] = str(3*i+j+1)
    return {"retained": True, "packets": packets, "pins": [tl.blake3_hex(encode(p)) for p in packets]}


def service_inputs(first, second, a, b, fractional=False):
    answers = deepcopy([a, b])
    for answer in answers:
        answer.update(anchor=None, digest=None, previous=None)
    return service_packets(first, second, fractional), answers


def trace_digest(packet):
    """Index the independently specified weighted edges by typed evidence."""
    sources = {s["id"]: s for s in packet["sources"]}
    destinations = {d["id"]: d for d in packet["destinations"]}
    index = {}
    for link in sorted(packet["links"], key=lambda r: (r["from"], r["to"])):
        s, d = sources[link["from"]], destinations[link["to"]]
        edge = [s["id"], s["content"], s["revision"], s["cas"], s["uncertainty"], d["id"], link["dth"]]
        for record, fields in [(s, ("content", "cas")),
                               (d, ("clause", "price", "approval", "workpaper", "outbox", "entry", "certificate"))]:
            for field in fields:
                if record[field] is not None:
                    index.setdefault(field + ":" + record[field], []).append(edge)
    return tl.blake3_hex(encode(index))


def signed_pin(case):
    """Calculate the FMT-OUTBOX-1 body pin separately from the bridge signer."""
    world = "sho.deplocal.1" if case in ("document_world", "retained_document", "retained_shared") else WORLD
    book = "BOOK2" if case == "document_book" else "BOOK1"
    period = "2026-04" if case == "document_period" else "2026-03"
    stamp = {"document_period": "2026-04-30", "document_date": "2026-03-30"}.get(case, "2026-03-31")
    approval = "approvalB" if case == "document_approval" else "approvalA"
    paper = h("paperB1" if case == "document_paper" else "paperA1")
    refs = ["wkp_A", "policy:pol_A", "ledger:" + h("ledgerA")]
    if case != "document_unapproved":
        refs.append("approval:" + approval)
    if case == "document_ambiguous":
        refs.append("approval:approvalB")
    compat = "other" if case == "document_compat" else "fpline.books-replay/1"
    workpaper = dict(compat_version=compat, workpaper_digest="blake3:" + paper, expected_predecessor="genesis")
    units = 10 if case in ("shared_posting", "retained_shared") else 5
    cents = units * 400 + int(case == "document_amount")
    legs = [dict(account=account, entity="GasCo", amount=f"{cents//100}.{cents%100:02d} USD",
                 side=side, dimensions={}, memo=None, ecfr_citation="18 CFR Part 201 Account " + account)
            for account, side in [("131", "debit"), ("489.2", "credit")]]
    body = dict(schema="fpline.outbox/1", intent_kind="PostEntry",
                principal_scope="other" if case == "document_principal" else "synthetic-books",
                preparer="other" if case == "document_preparer" else "fplined-books",
                idempotency_key=f"fpline1:{world}:fa.rev-usage:{book}:GasCo.gas:PM{period}:g0",
                effective_date=stamp, entry_class=dict(kind="Original"),
                evidence_refs=sorted(refs), workpaper=None if case == "document_unbound" else workpaper,
                entry=dict(description="Synthetic transportation collections", source_workflow=None, lines=legs))
    return tl.blake3_bytes(encode(body))


def signed_case(first, original, case="document", failure=None):
    # Re-pin even the wrong-scope documents so the specific scope guard
    # has to fire. A changed journal amount must fail the original pin.
    packet, answer = deepcopy((first, original))
    doc = signed_pin(case)
    pin = (signed_pin("document") if case == "document_amount" else doc).removeprefix("blake3:")
    packet["destinations"][0].update(outbox=pin, entry=None, certificate=None,
                                     missing=dict(at="entry", reason="pending"))
    answer["digest"] = tl.blake3_hex(encode(packet))
    for path in answer["forward"]:
        if path[3] == "A":
            path[8:] = [pin, "absent", "absent", "entry/pending"]
    answer["backward"] = sorted(answer["forward"], key=lambda p: (p[3], p[0]))
    request = dict(packets=[packet], pins=[answer["digest"]], signed=case, body_digest=doc)
    return case, request, {"refused": failure} if failure else [answer], "signed." + case


def shared_cases():
    for case in ("shared_posting", "retained_shared"):
        first, a = revision(1, None)
        doc = signed_pin(case)
        pin = doc.removeprefix("blake3:")
        for row in first["destinations"]:
            row.update(workpaper=h("paperA1"), approval=h("approvalA"), outbox=pin,
                       entry=h("postA1"), certificate=h("certA1"))
        for path in a["forward"]:
            path[7:11] = [h("paperA1"), pin, h("postA1"), h("certA1")]
        a.update(digest=tl.blake3_hex(encode(first)), backward=sorted(a["forward"], key=lambda p: (p[3], p[0])))
        second, b = revision(2, a["digest"])
        for row in second["destinations"]:
            row.update(workpaper=h("paperA2"), approval=h("approvalA"), outbox=h("outA2"),
                       entry=None, certificate=None, missing=dict(at="entry", reason="pending"))
        for path in b["forward"]:
            path[7:] = [h("paperA2"), h("outA2"), "absent", "absent", "entry/pending"]
        b.update(digest=tl.blake3_hex(encode(second)), backward=sorted(b["forward"], key=lambda p: (p[3], p[0])))
        if case == "retained_shared":
            request, answers = service_inputs(first, second, a, b)
        else:
            request = dict(packets=[first, second], pins=[a["digest"], b["digest"]])
            answers = [a, b]
        request.update(signed=case, body_digest=doc)
        yield case, request, answers, "signed.shared"
        if case == "shared_posting":
            yield from shared_edits(first, second, a)


def shared_edits(first, second, a):
    # Independently pin each contradictory posting, including a change to
    # B alone. A check against the first contributing path would miss it.
    for field in ("approval", "outbox", "entry", "certificate"):
        wrong = deepcopy(first)
        wrong["destinations"][1][field] = h("other " + field)
        yield "shared_" + field, dict(packets=[wrong], pins=[tl.blake3_hex(encode(wrong))]), \
            {"refused": field}, "destinations." + field
    wrong = deepcopy(second)
    wrong["destinations"][1]["missing"]["reason"] = "withdrawn"
    yield "shared_stop", dict(packets=[first, wrong], pins=[a["digest"], tl.blake3_hex(encode(wrong))]), \
        {"refused": "missing"}, "destinations.missing"
    for name in ("shared_reallocated", "shared_repriced", "shared_detached"):
        wrong = deepcopy(first)
        wrong.update(anchor=anchor(2), predecessor=a["digest"])
        if name == "shared_reallocated":
            for link, amount in zip(wrong["links"], [3, 3, 2, 2]):
                link["dth"] = str(amount)
        elif name == "shared_repriced":
            wrong["destinations"][1].update(recorded="2", price=h("new index"))
        else:
            wrong["destinations"][1].update(recorded="2", workpaper=h("new paper"),
                                            outbox=h("new outbox"), entry=h("new entry"))
        request = dict(packets=[first, wrong], pins=[a["digest"], tl.blake3_hex(encode(wrong))],
                       cuts=[(1, 1, 1), (2, 2, 1)])
        yield name, request, {"refused": "workpaper"}, "destinations.workpaper"
    for n, name in [(1, "claim_peer"), (2, "claim_prior")]:
        chain = deepcopy([first, second][:n])
        row = chain[-1]["sources"][1]
        row["cas"] = meter_root("N", n, row["dth"], claim="clm_M_1")
        row["content"] = measurement("N", n, row["dth"], claim="clm_M_1")
        request = dict(packets=chain, pins=[tl.blake3_hex(encode(p)) for p in chain], reuse_claim=n)
        yield name, request, {"refused": "claim"}, "sources.claim"


def fractional_cases():
    first, a = revision(1, None, fractional=True)
    second, b = revision(2, a["digest"], fractional=True)
    full = dict(packets=[first, second], pins=[a["digest"], b["digest"]], fractional=True)
    yield "mixed_scales", full, [a, b], "links.dth"
    shuffled = deepcopy(full)
    for packet in shuffled["packets"]:
        for key in ("sources", "destinations", "links"):
            packet[key].reverse()
    yield "mixed_order", shuffled, [a, b], "order"
    # A's signed 5 Dth originally combine 425 hundredths with 750
    # thousandths. Reopening and replaying must keep both original paths.
    case, request, answers, kind = signed_case(first, a, "retained_document")
    service, expected = service_inputs(request["packets"][0], second, answers[0], b, fractional=True)
    service.update(signed=case, body_digest=request["body_digest"], fractional=True)
    yield "mixed_retained", service, expected, kind

    for name, values, failure in [
        # Both margins agree, but the first meter cannot settle thousandths.
        ("quantum", ["4251/1000", "1999/1000", "749/1000", "3001/1000"], "quantum"),
        ("thirds", ["13/3", "23/12", "2/3", "37/12"], "quantum"),
        ("mixed_split", ["213/50", "2", "37/50", "3"], "split"),
        ("mixed_join", ["17/4", "2", "751/1000", "2999/1000"], "join"),
        ("unreduced", ["425/100", "2", "3/4", "3"], "quantity"),
        ("scaled_overflow", [str(2**127-1), "2", "3/4", "3"], "overflow"),
        # Both margins AND both meter scales agree, but the incoming
        # quantities changed under the original approved papers.
        ("mixed_reassigned", ["213/50", "199/100", "37/50", "301/100"], "workpaper"),
    ]:
        edit = deepcopy(first)
        for link, value in zip(edit["links"], values, strict=True):
            link["dth"] = value
        chain = [edit]
        cuts = [(1, 1, 1)]
        if name == "mixed_reassigned":
            edit.update(anchor=anchor(2), predecessor=a["digest"])
            chain.insert(0, first)
            cuts.append((2, 2, 1))
        request = dict(packets=chain, pins=[tl.blake3_hex(encode(p)) for p in chain],
                       cuts=cuts, fractional=True)
        yield name, request, {"refused": failure}, "links.dth"
    edit = deepcopy(first)
    edit["sources"][0]["dth"] = "313/50"
    yield "mixed_meter", dict(packets=[edit], pins=[tl.blake3_hex(encode(edit))], fractional=True), \
        {"refused": "measurement"}, "sources.dth"


def cases():
    first, a = revision(1, None)
    second, b = revision(2, a["digest"])
    pins = [a["digest"], b["digest"]]
    full = dict(packets=[first, second], pins=pins)
    yield "original", dict(packets=[first], pins=pins[:1]), [a], "source"
    yield "corrected", full, [a, b], "predecessor"
    shuffled = deepcopy(full)
    for packet in shuffled["packets"]:
        for key in ("sources", "links", "destinations"):
            packet[key].reverse()
    yield "permutation", shuffled, [a, b], "order"
    service, expected = service_inputs(first, second, a, b)
    yield "retained", service, expected, "retained_meters"
    # Late evidence for the very same allocation is allowed. Only the
    # posting advances. The measurements and approved papers stay put.
    posted = deepcopy(second)
    posted.update(anchor=anchor(3), predecessor=b["digest"])
    posted["destinations"][1].update(recorded="3", entry=h("postB2"), certificate=h("certB2"), missing=None)
    final = deepcopy(b)
    final.update(anchor=posted["anchor"], previous=b["digest"], digest=tl.blake3_hex(encode(posted)))
    for path in final["forward"]:
        if path[3] == "B":
            path[-3:] = [h("postB2"), h("certB2"), "complete"]
    final["backward"] = sorted(final["forward"], key=lambda p: (p[3], p[0]))
    yield "posted", dict(packets=[first, second, posted], pins=pins+[final["digest"]],
                         cuts=[(1, 1, 1), (2, 2, 2), (3, 3, 2)]), [a, b, final], "certificate"

    # Two agreements contribute to the same report certificate. A query
    # from that certificate must find all four edges and exactly ten Dth.
    partial = deepcopy(first)
    partial["destinations"][0].update(outbox=None, entry=None, certificate=None,
                                      missing=dict(at="outbox", reason="awaiting_dispatch"))
    partial["destinations"][1].update(certificate=None, missing=dict(at="certificate", reason="awaiting_close"))
    early = deepcopy(a)
    early["digest"] = tl.blake3_hex(encode(partial))
    for path in early["forward"]:
        if path[3] == "A":
            path[8:] = ["absent", "absent", "absent", "outbox/awaiting_dispatch"]
        else:
            path[10:] = ["absent", "certificate/awaiting_close"]
    early["backward"] = sorted(early["forward"], key=lambda p: (p[3], p[0]))
    complete = deepcopy(first)
    complete.update(anchor=anchor(2), predecessor=early["digest"])
    report = h("shared trial certificate")
    for row in complete["destinations"]:
        row.update(recorded="2", certificate=report)
    late = deepcopy(a)
    late.update(anchor=complete["anchor"], previous=early["digest"], digest=tl.blake3_hex(encode(complete)))
    for path in late["forward"]:
        path[10] = report
    late["backward"] = sorted(late["forward"], key=lambda p: (p[3], p[0]))
    yield "shared_report", dict(packets=[partial, complete], pins=[early["digest"], late["digest"]],
                                cuts=[(1, 1, 1), (2, 2, 1)]), [early, late], "certificate"
    yield signed_case(first, a)
    # Reopen the shadow ledger before tracing the same kind of signed
    # document. The corrected meter readings must not inherit it.
    case, request, answers, kind = signed_case(first, a, "retained_document")
    service, expected = service_inputs(request["packets"][0], second, answers[0], b)
    service.update(signed=case, body_digest=request["body_digest"])
    yield case, service, expected, kind

    # Same second and context heads. Only the decimal publication counter
    # orders these snapshots. Re-pin both endpoints in each direction.
    for start, end in [(9, 10), (10, 9)]:
        left, right = deepcopy(first), deepcopy(first)
        left["anchor"] = anchor(1, start)
        left_pin = tl.blake3_hex(encode(left))
        right.update(anchor=anchor(1, end), predecessor=left_pin)
        right_pin = tl.blake3_hex(encode(right))
        expected = [dict(a, anchor=left["anchor"], digest=left_pin),
                    dict(a, anchor=right["anchor"], digest=right_pin, previous=left_pin)]
        tied = dict(packets=[left, right], pins=[left_pin, right_pin], cuts=[(1, start, 1), (1, end, 1)])
        if end > start:
            yield "same_second", tied, expected, "cut"
        else:
            yield "reverse_cut", tied, {"refused": "cut"}, "cut"

    # Unlike a simple pin mismatch, these internally balanced edits have
    # independent, matching revision digests. Reject the history itself.
    for name in ("renamed", "reused", "reallocated"):
        edit = deepcopy(first if name == "reallocated" else second)
        edit.update(anchor=anchor(2), predecessor=a["digest"])
        target = edit["destinations"][0]
        if name == "renamed":
            target.update(id="C", recorded="1", workpaper=first["destinations"][0]["workpaper"])
            for link in edit["links"]:
                if link["to"] == "A":
                    link["to"] = "C"
            edit["destinations"].sort(key=lambda r: r["id"])
            edit["links"].sort(key=lambda r: (r["from"], r["to"]))
        elif name == "reused":
            target["workpaper"] = first["destinations"][0]["workpaper"]
        else:
            # Both original source and agreement totals are unchanged.
            for link, amount in zip(edit["links"], [3, 3, 2, 2]):
                link["dth"] = str(amount)
        cut = (2, 2, 1 if name == "reallocated" else 2)
        packet = dict(packets=[first, edit], pins=[a["digest"], tl.blake3_hex(encode(edit))],
                      cuts=[(1, 1, 1), cut])
        yield name, packet, {"refused": "stale" if name == "renamed" else "workpaper"}, "destinations.workpaper"

    # All quantities, source revisions and the independently supplied pins
    # still agree. Only the financial reference was reassigned.
    for field in ("outbox", "entry"):
        for origin, donor in [("old", first["destinations"][0]), ("peer", first["destinations"][1])]:
            changed = deepcopy(second if origin == "old" else first)
            changed["destinations"][0][field] = donor[field]
            chain = [first, changed] if origin == "old" else [changed]
            yield origin + "_" + field, dict(packets=chain, pins=[tl.blake3_hex(encode(p)) for p in chain]), \
                {"refused": field}, "destinations." + field
    for field in ("approval", "outbox", "entry"):
        changed = deepcopy(first)
        changed.update(anchor=anchor(2), predecessor=a["digest"])
        changed["destinations"][0].update(recorded="2", **{field: h("other " + field)})
        packet = dict(packets=[first, changed], pins=[a["digest"], tl.blake3_hex(encode(changed))],
                      cuts=[(1, 1, 1), (2, 2, 1)])
        yield "retarget_" + field, packet, {"refused": "workpaper" if field == "approval" else field}, "destinations." + field

    for field in ("outbox", "entry"):
        changed = deepcopy(first)
        changed.update(anchor=anchor(2), predecessor=a["digest"])
        row = changed["destinations"][0]
        row.update(recorded="2", entry=None, certificate=None, missing=dict(at=field, reason="pending"))
        if field == "outbox":
            row["outbox"] = None
        packet = dict(packets=[first, changed], pins=[a["digest"], tl.blake3_hex(encode(changed))],
                      cuts=[(1, 1, 1), (2, 2, 1)])
        yield "drop_" + field, packet, {"refused": field}, "destinations." + field

    for field, failure in [("world", "world"), ("book", "book"), ("period", "period"), ("date", "period"),
                           ("principal", "principal"), ("preparer", "principal"), ("paper", "workpaper"),
                           ("compat", "workpaper"), ("unbound", "workpaper"), ("approval", "approval"),
                           ("unapproved", "approval"), ("ambiguous", "approval"),
                           ("amount", "outbox"), ("mac", "authentication"), ("zero", "authentication"),
                           ("encoding", "encoding")]:
        yield signed_case(first, a, "document_" + field, failure)

    changes = [
        ("world", "sources", 0, "world", "sim.w7kq2ma.4e81c0d9", "world"),
        ("book", "destinations", 1, "book", "BOOK2", "book"),
        ("unit", "sources", 0, "unit", "Mcf", "basis"),
        ("basis", "links", 0, "basis", "wet", "basis"),
        ("cycle", "links", 0, "to", "M", "cycle"),
        ("orphan", "links", 0, "from", "X", "source"),
        ("absent", "links", 0, "to", "Z", "destination"),
        ("duplicate", "links", 0, "to", "B", "duplicate"),
        ("future", "sources", 0, "recorded", "3", "future"),
        ("later_bill", "destinations", 1, "recorded", "3", "future"),
        ("stale", "sources", 0, "revision", "1", "stale"),
        ("denied", "sources", 1, "content", h("unknown"), "unapproved"),
        ("alias", "sources", 1, "content", measurement("M", 2, 5), "repeated_source"),
        ("cas", "sources", 1, "cas", measurement("N", 2, 3), "cas"),
        ("swap_root", "sources", 1, "cas", meter_root("M", 2, 5), "cas"),
        ("quantity", "sources", 1, "dth", "7", "measurement"),
        ("promotion", "sources", 1, "origin", "observed", "origin"),
        ("expired", "destinations", 0, "until", "2026-03-07", "effective"),
        ("not_yet", "destinations", 0, "effective", "2026-03-08", "effective"),
        ("gap", "destinations", 1, "certificate", h("unlinked"), "gap"),
        ("join", "destinations", 0, "dth", "5", "join"),
        ("day", "scope", None, "end", "1772982000", "gas_day"),
        ("fork", "scope", None, "fork", "fork2", "fork"),
        ("arm", "scope", None, "arm", "baseline", "scope"),
        ("overlap", "root", None, "predecessor", None, "overlap"),
        ("predecessor", "root", None, "predecessor", h("orphan"), "predecessor"),
        ("anchor", "root", None, "anchor", anchor(1), "anchor"),
        ("reprice", "destinations", 0, "price", h("edited"), "pin"),
    ]
    for i, link in enumerate(second["links"]):
        changes.append((f"split{i}", "links", i, "dth", str(int(link["dth"]) + 1), "split"))
    for name, kind, index, field, value, failure in changes:
        changed = deepcopy(full)
        target = changed["packets"][1]
        if kind != "root":
            target = target[kind]
        if index is not None:
            target = target[index]
        check(target[field] != value, "ineffective edit")
        target[field] = value
        yield name, changed, {"refused": failure}, f"{kind}.{field}"
    yield from fractional_cases()
    yield from shared_cases()

    # The row, source frame and independently pinned revision agree on the
    # root. The object itself describes a different observation.
    for fault, root in [
        ("peer", meter_root("M", 2, 5)),
        ("prior", meter_root("N", 1, 4)),
        ("claim", meter_root("N", 2, 3, claim="clm_other")),
        ("precision", meter_root("N", 2, 3, scale=3)),
        ("quantity", meter_root("N", 2, F(301, 100))),
    ]:
        edited = deepcopy(second)
        edited["sources"][1].update(cas=root, content=measurement("N", 2, 3, root))
        chain = [first, edited]
        request = {"packets": chain, "pins": [tl.blake3_hex(encode(p)) for p in chain], "wrong_evidence": fault}
        yield "evidence_" + fault, request, {"refused": "cas"}, "sources.cas"


def monthly_cases(retained=False):
    """Two approved compressor invoices. Each replaces the preceding charge in full."""
    check(tl.blake3_file(str(FIXTURE)) == PIN, "tax input changed")
    tax = json.loads(FIXTURE.read_bytes())["gas"]
    world = "sho.deplocal.1" if retained else WORLD
    for partial in (False, True):
        papers, packets, expected = [], [], []
        for i in range(2):
            prior = tl.blake3_hex(encode(packets[-1])) if packets else None
            packet, _ = revision(i + 1, prior)
            for row in [packet["scope"], *packet["sources"], *packet["destinations"]]:
                row["book"] = "bk_gas"
            # The approved work order covers A alone when B awaits dispatch.
            dth = (5, 4)[i] if partial else (10, 8)[i]
            charge = dth * 400
            documents = []
            for item, kind, basis in [
                ("maintenance", "compressor_maintenance", {"invoice_cents": str(charge)}),
                ("audit", "professional_services", {"invoice_cents": "50"}),
                ("labor", "compressor_payroll", {"hourly_cents": "2000", "minutes": 30}),
            ]:
                doc = {"id": item, "kind": kind, "party": item, "cost_center": "C1",
                       "date": "2026-03-07", "due": "2026-04-01",
                       "source_digest": h(item + encode(basis).decode()), **basis}
                documents.append({"document": doc, "digest": tl.blake3_hex(encode(doc))})
            costs = {"policy": "pol_gas_operations_v1", "income_before_cents": "2000000",
                     "income_tax_cents": "100000", "other_tax_scope": None, "items": documents,
                     "controls": {"om-transmission": str(charge), "om-ag": "50", "payroll-accrual": "1000"}}
            paper = approve({"book": "bk_gas", "world": world, "period": "2026-03", "generation": i,
                             "replaces": papers[-1]["approved_digest"] if papers else None,
                             "locator": f"wkp_compressor_{i}", "ledger": h(f"ledger{i}"),
                             "policy": "pol_compressor", "tax": tax, "operating_accruals": costs,
                             "returns": {"income_cents": str(1900000-charge-1050), "rate_base_cents": "20000000",
                                         "equity_bps": 5000, "debt_return_cents": "100000"}})
            papers.append(paper)
            for dest in packet["destinations"]:
                if not partial or dest["id"] == "A":
                    dest.update(workpaper=paper["approved_digest"], approval=h(paper["approval"]))
                dest.update(outbox=None, entry=None, certificate=None,
                            missing={"at": "outbox", "reason": "awaiting_dispatch"})
            packets.append(packet)
            expected.append({"generation": str(i), "count": "1", "cents": str(charge),
                             "key": f"fpline1:{world}:fa.om-transmission:bk_gas:GasCo.gas:PM2026-03:g{i}",
                             "edges": "2" if partial else "4", "dth": str(dth),
                             "pending": str(dth) if partial else "0"})
        books = {"schema": "fpline.books-replay/1", "world": world,
                 "months": [{"book": "bk_gas", "period": "2026-03", "vintages": papers}]}
        request = {"books": books, "package_pin": tl.blake3_hex(encode(books)),
                   "packets": packets, "pins": [tl.blake3_hex(encode(p)) for p in packets]}
        if retained:
            request.update(service_packets(*packets))
            if partial:
                yield "installed_partial", dict(request, mode="partial"), {"months": expected}, "installed.partial"
                continue
            yield "installed_active", dict(request, mode="active"), {"months": expected}, "installed.active"
            # The first paper matches. Change only the second ledger and
            # approve it again, keeping both invoices and the signer.
            installed = deepcopy(books)
            other = installed["months"][0]["vintages"]
            other[1] = approve(dict(other[1]["workpaper"], ledger=h("different ledger")))
            foreign = dict(request, mode="foreign", installed=installed, installed_pin=tl.blake3_hex(encode(installed)))
            yield "installed_foreign", foreign, {"refused": "stale"}, "installed.foreign"
            for mode, fault in [
                ("public", "authorization"), ("selector", "selection"), ("verb", "selection"),
                ("wrong_pin", "month pin"), ("wrong_key", "document authentication"), ("stale_meter", "stale"),
            ]:
                yield "installed_" + mode, dict(request, mode=mode), {"refused": fault}, "installed." + mode
            continue
        if partial:
            yield "month_partial", dict(request, mode="partial"), {"months": expected}, "month.partial"
            continue
        yield "month_active", dict(request, mode="active"), {"months": expected}, "month.active"
        shuffled = deepcopy(request)
        for packet in shuffled["packets"]:
            for k in ("destinations", "links", "sources"):
                packet[k].reverse()
        yield "month_permuted", dict(shuffled, mode="active"), {"months": expected}, "month.order"
        for mode, fault in [
            ("superseded", "superseded"), ("later", "outbox"), ("wrong_approval", "approval"),
            ("wrong_paper", "workpaper"), ("wrong_pin", "month pin"), ("wrong_key", "document authentication"),
            ("world", "world"), ("period", "period"), ("book", "book"),
        ]:
            yield "month_" + mode, dict(request, mode=mode), {"refused": fault}, "month." + mode


def check_month_trace(packet, result, inputs):
    """Rebuild both allocations using the published anchors and ordered journal pins."""
    previous = None
    proofs = result.pop("proofs", [])
    if len(proofs) != len(packet["packets"]):
        return False
    for i, (template, proof) in enumerate(zip(packet["packets"], proofs, strict=True)):
        canonical = deepcopy(template)
        for k, fields in [("sources", ["id"]), ("destinations", ["id"]), ("links", ["from", "to"])]:
            canonical[k].sort(key=lambda row: tuple(row[f] for f in fields))
        canonical["predecessor"] = previous
        if packet.get("retained"):
            canonical["anchor"] = proof["anchor"]
            inputs[f"cut_{i}"] = "blake3:" + proof["anchor"]
        elif proof["anchor"] != canonical["anchor"]:
            return False
        for row in canonical["destinations"]:
            if packet["mode"] != "partial" or row["id"] == "A":
                row.update(outbox=proof["body"], missing={"at": "entry", "reason": "pending"})
        previous = tl.blake3_hex(encode(canonical))
        if previous != proof["revision"] or trace_digest(canonical) != proof["trace"]:
            return False
        for k in ("body", "month", "revision", "trace"):
            inputs[f"{k}_{i}"] = "blake3:" + proof[k]
    return all(proofs[0][k] != proofs[1][k] for k in ("body", "month", "anchor"))


def reader():
    if "BD1007_PROBE" not in os.environ:
        check(os.environ.get("XTASK_BIN") == "/usr/bin/false", "use the Cargo test")
        return "/usr/bin/false", tl.blake3_file("/usr/bin/false")
    path = cargo_parent.executable()
    check(path == Path(os.environ["BD1007_PROBE"]) and path.name.startswith("e2e_bd_1007-")
          and cargo_parent.profile_dir(path), "unexpected Cargo parent")
    pin = tl.blake3_file(str(path))
    check(pin == "blake3:" + os.environ["BD1007_PROBE_DIGEST"], "unbound reader")
    return str(path), pin


def refusal(field):
    if not field:
        return None
    if field in ("split", "join", "unallocated", "quantum"):
        return dict(code="FPLINE-REF-101", title="AllocationIncomplete")
    if field == "world":
        return dict(code="FPLINE-REF-305", title="WorldMismatch")
    if field == "authorization":
        return {"code": "FPLINE-REF-306", "title": "RoleNotHeld"}
    if field == "basis":
        return dict(code="FPLINE-REF-180", title="BasisMismatch")
    if field in ("anchor", "future", "stale", "cut"):
        return dict(code="FPLINE-REF-561", title="StaleAnchor")
    return dict(code="FPLINE-REF-103", title="SupportMismatch")


probe, digest = reader()
entries = [*cases(), *monthly_cases(), *monthly_cases(retained=True)]
pins = dict(registry=tl.blake3_file(str(ROOT / "registries/gates.toml")),
            stack_lock=tl.blake3_file(str(ROOT / "franken-stack.lock")),
            fixtures=tl.blake3_file(__file__), script=tl.blake3_file(str(ROOT / "tests/e2e/bd_1007.sh")),
            timezone="blake3:" + TZ)
pins["cargo_parent"] = tl.blake3_file(cargo_parent.__file__)
pins["bin:service"] = digest
label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
log = tl.TestlogWriter("BD-1007", str(ROOT), __file__, "integration", pins, label,
                       replay_argv=["bash", "tests/e2e/bd_1007.sh"])
cmd = [probe, "--ignored", "--exact", "explain_decision", "--nocapture", "--test-threads=1"]
for name, packet, expected, kind in entries:
    if isinstance(expected, list):
        for row, answer in zip(packet["packets"], expected, strict=True):
            answer["trace"] = trace_digest(row)
    if not packet.get("retained") and "cuts" not in packet:
        packet = dict(packet, cuts=[(n, n, n) for n in range(1, len(packet["packets"])+1)])
    raw = encode(packet)
    started = time.monotonic_ns()
    run = subprocess.run(cmd, input=raw, capture_output=True, timeout=30, check=False)
    elapsed = (time.monotonic_ns() - started) / 1e6
    marker = b"BD1007_JSON:"
    lines = [line.split(marker, 1)[1] for line in run.stdout.splitlines() if marker in line]
    rc = run.returncode
    actual = json.loads(lines[0]) if rc == 0 and len(lines) == 1 else dict(exit=rc, replies=len(lines))
    denied = refusal(actual.get("refused")) if isinstance(actual, dict) else None
    execution = dict(bin="service", bin_digest=digest, argv=cmd, env={}, exit=rc if rc >= 0 else None,
                     signal=-rc if rc < 0 else None, outcome="exit_no_envelope" if rc >= 0 else "signal",
                     envelope_digest=None, envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
    inputs = dict(pins, packet=tl.blake3_bytes(raw), source="blake3:" + packet["pins"][-1])
    if "body_digest" in packet:
        inputs["outbox_body"] = packet["body_digest"]
    if "books" in packet:
        inputs["tax"] = PIN
        inputs["package"] = "blake3:" + packet["package_pin"]
        if "installed_pin" in packet:
            inputs["installed"] = "blake3:" + packet["installed_pin"]
        inputs["oracle"] = tl.blake3_file(str(ROOT / "tests/e2e/bd142_books.py"))
        if "months" in actual and not check_month_trace(packet, actual, inputs):
            actual["invalid_trace"] = True
    for i, row in enumerate(packet["packets"]):
        for j, source in enumerate(row["sources"]):
            inputs[f"frame_{i}_{j}"] = "blake3:" + source["content"]
            inputs[f"cas_{i}_{j}"] = "blake3:" + source["cas"]
    if packet.get("retained"):
        # Only the two published anchor digests depend on the running service.
        # Recompute the predecessor chain and all approved pins from our inputs.
        if isinstance(actual, list) and len(actual) == len(expected):
            previous = None
            for i, (template, answer, result) in enumerate(zip(packet["packets"], expected, actual)):
                published = result["anchor"]
                check(len(bytes.fromhex(published)) == 32, "invalid service anchor")
                approved = dict(template, anchor=published, predecessor=previous)
                pin = tl.blake3_hex(encode(approved))
                answer.update(digest=pin, anchor=published, previous=previous or "start")
                inputs[f"approval_{i}"] = "blake3:" + pin
                inputs[f"cut_{i}"] = "blake3:" + published
                previous = pin
            check(inputs["cut_0"] != inputs["cut_1"], "service reused anchor")
    else:
        head, serial, _ = packet["cuts"][-1]
        inputs["cutoff"] = "blake3:" + anchor(head, serial)
    ok = actual == expected and rc == 0
    log.emit(step=name, inputs=inputs, seed=dict(kind="lab", value="0"),
             expected=dict(tl.capture_typed_value(expected), src="spec:BD-1007"),
             observed=tl.capture_typed_value(actual), cmp_op="eq", verdict="PASS" if ok else "FAIL",
             decision="refused" if denied else "accepted" if ok else "none",
             reason=None if ok else kind, refusal=denied, fault=None, exec_rec=execution, elapsed_ms=elapsed)
out = os.environ.get("FPLINE_TESTLOG_OUT") or str(Path(tempfile.mkdtemp(
    prefix="bd1007-", dir=os.environ.get("BIG_SCRATCH"))) / "explain.ndjson")
report = log.finish_and_write(out)
print(json.dumps({k: str(v) for k, v in report.items()}))
sys.exit(int(report["verdict"] != "PASS"))
