#!/usr/bin/env python3
"""BD-285: build the Form 6 Page 700 DBF oracle (Keystone 2020) from FERC's published DBF archive.

A lab-lane tool, outside every product closure. It reads F6_ANNUAL_COST_SERV.DBF by the dBase /
Visual FoxPro table layout alone (fpline's own decoder is not used), twice: once by each field
descriptor's stated displacement and once by unpacking the record with the declared widths in
order; the two must agree, and every decoded value must re-encode to its exact bytes. Helpers for
hashing and canonical JSON come from oracle_p700_handcheck.py, loaded by path.

    python3 -I scripts/oracle_p700_dbf_handcheck.py ARCHIVE_DIR data/fixtures/bd-285

ARCHIVE_DIR holds ferc6-2020.zip. b3sum must be on PATH.
"""
import hashlib
import importlib.util
import os
import re
import struct
import sys
import tomllib
import zipfile
from datetime import date, datetime, timezone

SHARED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "oracle_p700_handcheck.py")
_spec = importlib.util.spec_from_file_location("oracle_p700_handcheck", SHARED)
h = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(h)
Refused = h.Refused
RECORD = "21965243"
NUMERIC = re.compile(rb" *(-?[0-9]*(?:\.[0-9]+)?)")


def header(blob):
    if len(blob) < 32:
        raise Refused("table shorter than a header")
    version, yy, mm, dd, nrec, hlen, rlen = struct.unpack("<BBBBIHH", blob[:12])
    fields, pos = [], 32
    while True:
        if pos >= hlen or pos >= len(blob):
            raise Refused("field descriptors run past the header")
        if blob[pos] == 0x0D:
            break
        d = blob[pos:pos + 32]
        name = d[:11].split(b"\0")[0]
        if not re.fullmatch(rb"[A-Za-z_][A-Za-z0-9_]*", name):
            raise Refused(f"field name {name!r}")
        fields.append({"name": name.decode("ascii"), "type": chr(d[11]),
                       "displacement": struct.unpack("<I", d[12:16])[0],
                       "length": d[16], "decimals": d[17], "flags": d[18]})
        pos += 32
    if sum(f["length"] for f in fields) + 1 != rlen:
        raise Refused("field widths do not add up to the record length")
    offset = 1
    for f in fields:
        if f["displacement"] != offset:
            raise Refused(f"field {f['name']} displacement {f['displacement']} is not {offset}")
        offset += f["length"]
    end = hlen + nrec * rlen
    if len(blob) < end or blob[end:] not in (b"", b"\x1a"):
        raise Refused(f"table is {len(blob)} bytes; header says {end} plus an optional end marker")
    return {"version": version, "last_update_bytes": [yy, mm, dd], "records": nrec,
            "header_length": hlen, "record_length": rlen, "terminator_at": pos,
            "trailer": blob[end:].hex(), "fields": fields}


def decode(field, raw):
    """(value, re-encoded bytes) for one field."""
    kind = field["type"]
    if kind == "I":
        if len(raw) != 4:
            raise Refused(f"{field['name']}: an I field is 4 bytes")
        v = int.from_bytes(raw, "little", signed=True)
        return {"t": "int", "v": str(v)}, v.to_bytes(4, "little", signed=True)
    if kind == "N":
        m = NUMERIC.fullmatch(raw)
        if not m:
            raise Refused(f"{field['name']}: {raw!r} is not a right-justified number")
        text = m.group(1).decode("ascii")
        if text in ("", "-"):
            return ({"t": "blank"} if text == "" else None), raw if text == "" else b""
        whole, _, frac = text.lstrip("-").partition(".")
        mantissa = int((whole + frac) or "0")
        value = {"t": "exact", "v": str(-mantissa if text.startswith("-") else mantissa), "scale": len(frac),
                 "basis": f"dbf N({field['length']},{field['decimals']}), no unit"}
        return value, text.encode("ascii").rjust(field["length"], b" ")
    if kind == "C":
        return {"t": "str", "v": raw.decode("latin-1")}, raw.decode("latin-1").encode("latin-1")
    if kind == "L":
        table = {b"T": True, b"t": True, b"Y": True, b"y": True, b"F": False, b"f": False, b"N": False, b"n": False}
        if raw in table:
            return {"t": "bool", "v": table[raw]}, raw
        if raw in (b"?", b" "):
            return {"t": "unset"}, raw
        raise Refused(f"{field['name']}: logical byte {raw!r}")
    if kind == "D":
        if raw == b" " * 8:
            return {"t": "blank"}, raw
        if not re.fullmatch(rb"[0-9]{8}", raw):
            raise Refused(f"{field['name']}: date bytes {raw!r}")
        text = raw.decode("ascii")
        try:
            iso = date(int(text[:4]), int(text[4:6]), int(text[6:])).isoformat()
        except ValueError:
            return {"t": "invalid_date", "v": text}, raw
        return {"t": "date", "v": iso}, iso.replace("-", "").encode("ascii")
    if kind == "M":
        if len(raw) != 4:
            raise Refused(f"{field['name']}: an M field is 4 bytes here")
        block = int.from_bytes(raw, "little")
        return {"t": "memo_block", "v": str(block)}, block.to_bytes(4, "little")
    if kind == "0":
        return {"t": "null_flags", "v": raw.hex()}, bytes.fromhex(raw.hex())
    raise Refused(f"{field['name']}: field type {kind} is not read by this tool")


def nulls(fields, values, flags_raw, i):
    """Mark the nullable fields (descriptor flag 0x02) whose _NullFlags bit is set, in field order."""
    nullable = [f["name"] for f in fields if f["flags"] & 0x02 and f["type"] != "0"]
    if flags_raw is None:
        if nullable:
            raise Refused(f"record {i}: nullable fields but no _NullFlags column")
        return
    bits = int.from_bytes(flags_raw, "little")
    if len(nullable) > 8 * len(flags_raw) or bits >> len(nullable):
        raise Refused(f"record {i}: _NullFlags bits do not match the nullable fields")
    for k, name in enumerate(nullable):
        if bits >> k & 1:
            values[name]["null"] = True


def records(blob, head):
    fields, hlen, rlen = head["fields"], head["header_length"], head["record_length"]
    layout = struct.Struct("<c" + "".join(f"{f['length']}s" for f in fields))
    out = []
    for i in range(head["records"]):
        start = hlen + i * rlen
        raw = blob[start:start + rlen]
        flag = raw[:1]
        if flag not in (b" ", b"*"):
            raise Refused(f"record {i}: deletion byte {flag!r}")
        by_displacement = {f["name"]: raw[f["displacement"]:f["displacement"] + f["length"]] for f in fields}
        unpacked = layout.unpack(raw)
        by_width = {f["name"]: unpacked[k + 1] for k, f in enumerate(fields)}
        if by_displacement != by_width or unpacked[0] != flag:
            raise Refused(f"record {i}: the two readings disagree")
        values = {}
        for f in fields:
            value, again = decode(f, by_displacement[f["name"]])
            if value is None or again != by_displacement[f["name"]]:
                raise Refused(f"record {i}: {f['name']} {by_displacement[f['name']]!r} does not re-encode")
            values[f["name"]] = {"raw_hex": by_displacement[f["name"]].hex(), "value": value}
        flags_field = next((f for f in fields if f["type"] == "0"), None)
        nulls(fields, values, by_displacement[flags_field["name"]] if flags_field else None, i)
        out.append({"record_number": i, "byte_offset": start, "deleted": flag == b"*",
                    "raw_hex": raw.hex(), "fields": values})
    return out


def number(rec, name):
    """An I field, or an N field holding a whole number, as int; else None."""
    v = rec["fields"][name]["value"]
    if v["t"] == "int" or (v["t"] == "exact" and v["scale"] == 0):
        return int(v["v"])
    return None


def flags(recs):
    live = [r for r in recs if not r["deleted"]]
    keys = {}
    for r in live:
        k = (number(r, "SPPLMNT_NU"), number(r, "REPORT_PRD"), number(r, "ROW_NUMBER"))
        keys[k] = keys.get(k, 0) + 1
    return {
        "D1-supplement": any((number(r, "SPPLMNT_NU") or 0) > 0 for r in recs),
        "D2-deleted": any(r["deleted"] for r in recs),
        "D3-two-records-one-row": any(n > 1 for n in keys.values()),
        "D4-blank-number": any(r["fields"]["CURR_YR"]["value"]["t"] == "blank" for r in live),
    }


def main(archive_dir, out_dir):
    selection_bytes = h.slurp(os.path.join(out_dir, "selection-p700-dbf.toml"))
    selection = tomllib.loads(selection_bytes.decode())
    src = selection["source"]
    path = os.path.join(archive_dir, src["archive"])
    archive = h.slurp(path)
    md5 = hashlib.md5(archive).hexdigest()
    if md5 != src["archive_md5"]:
        raise Refused(f"archive md5 {md5} is not the rule's {src['archive_md5']}")
    with zipfile.ZipFile(path) as z:
        table = z.read(src["table"])
        names_table = z.read(src["respondent_table"])
    head = header(table)
    recs = records(table, head)
    names_head = header(names_table)
    names = {}
    for r in records(names_table, names_head):
        if not r["deleted"]:
            names.setdefault(number(r, "RESPONDENT"), r["fields"]["RESPONDEN2"]["value"]["v"].rstrip())
    rules = {x["id"]: x for x in selection["rule"]}
    year = rules["R1-keystone"]["report_year"]
    by_resp = {}
    for r in recs:
        if number(r, "REPORT_YEA") == year:
            by_resp.setdefault(number(r, "RESPONDENT"), []).append(r)
    chosen, log = {}, []
    keystone = rules["R1-keystone"]["respondent"]
    chosen[keystone] = ["R1-keystone"]
    log.append({"rule": "R1-keystone", "respondent": keystone, "records": len(by_resp.get(keystone, []))})
    for hazard in rules["R2-hazards"]["hazards"]:
        hit = next((resp for resp in sorted(by_resp) if resp != keystone and flags(by_resp[resp])[hazard["id"]]), None)
        log.append({"rule": hazard["id"], "respondent": hit} if hit is not None else
                   {"rule": hazard["id"], "respondent": None, "note": "no 2020 respondent has this property"})
        if hit is not None:
            chosen.setdefault(hit, []).append(hazard["id"])
    tool_sha = hashlib.sha256(h.slurp(os.path.abspath(__file__))).hexdigest()
    shared_sha = hashlib.sha256(h.slurp(SHARED)).hexdigest()
    row110 = [r["record_number"] for r in by_resp.get(keystone, []) if number(r, "ROW_NUMBER") == 110]
    fixture = {
        "schema": "fpline.filing-handcheck-dbf/1",
        "oracle_id": "filing-handcheck/6-700-dbf-2020",
        "named_oracles": {selection["named_oracle"]: {"respondent": keystone, "row_number": 110, "record_numbers": row110}},
        "bead": "BD-285",
        "form": "6",
        "page": "700",
        "report_year": year,
        "source": {
            "archive": src["archive"], "archive_md5": md5, "archive_sha256": hashlib.sha256(archive).hexdigest(),
            "member": src["table"], "member_sha256": hashlib.sha256(table).hexdigest(), "member_bytes": len(table),
            "respondent_member": src["respondent_table"],
            "respondent_member_sha256": hashlib.sha256(names_table).hexdigest(),
        },
        "table": head,
        "respondents": [{"respondent": resp, "name": names.get(resp), "selected_by": reasons,
                         "flags": {k: v for k, v in flags(by_resp.get(resp, [])).items() if v},
                         "records": by_resp.get(resp, [])} for resp, reasons in sorted(chosen.items())],
        "rule_log": log,
        "reading": {"tool": "scripts/oracle_p700_dbf_handcheck.py", "tool_sha256": tool_sha,
                    "shared_tool": "scripts/oracle_p700_handcheck.py", "shared_tool_sha256": shared_sha,
                    "selection_sha256": hashlib.sha256(selection_bytes).hexdigest(),
                    "method": "every record read by descriptor displacement and by declared widths in order, agreeing; every value re-encoded to its bytes"},
    }
    body = h.canonical(fixture)
    folder = os.path.join(out_dir, "form6-p700-dbf")
    os.makedirs(folder, exist_ok=True)
    stem = "6-700-dbf-2020"
    h.spill(os.path.join(folder, stem + ".json"), body)
    capture = {
        "schema": "FMT-ORACLE-1",
        "oracle_id": fixture["oracle_id"],
        "version": 1,
        "bead_ref": "BD-285",
        "source": f"zenodo:{RECORD}/{src['archive']}!{src['table']}",
        "retrieved_at": datetime.fromtimestamp(os.stat(path).st_mtime, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "publisher_version": f"{src['archive']} md5 {md5}",
        "licence": f"public record (FERC Form 6 DBF archive); archive public domain (Zenodo {RECORD})",
        "inputs_digest": h.b3(table),
        "outputs_digest": h.b3(body),
        "sha256": "sha256:" + hashlib.sha256(body).hexdigest(),
        "command": "python3 -I scripts/oracle_p700_dbf_handcheck.py ARCHIVE_DIR data/fixtures/bd-285",
        "captured_by": selection["captured_by"],
        "reviewer": "",
        "review_status": "pending_independent_review",
        "cohort_ids": ["C001060"],
        "cfr_edition": None,
        "regulation_derived": False,
        "payload_bytes": len(body),
        "target_path": f"data/fixtures/bd-285/form6-p700-dbf/{stem}.json",
    }
    h.spill(os.path.join(folder, stem + ".capture.json"), h.canonical(capture))
    print(f"{sum(len(by_resp.get(r, [])) for r in chosen)} records of {len(chosen)} respondents written to {folder}")
    for entry in log:
        print(" ", entry)
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    try:
        sys.exit(main(sys.argv[1], sys.argv[2]))
    except Refused as why:
        print(f"refused: {why}", file=sys.stderr)
        sys.exit(1)
