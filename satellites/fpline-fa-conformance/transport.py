"""Source-level March transportation reconciliation and single-receipt proofs."""
import argparse
from datetime import date
import hashlib
import json
from pathlib import Path
import re
import struct
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/e2e"))
sys.path.insert(0, str(ROOT / "crates/fpline-service"))
import testlog_v1 as tl
from fa_process import encode, persist, require, unique

DOMAIN = "fpline.transport.v1"
KEY = "fpline1:sim.w7kq2ma.00000000:fa.rev:RC:ENT-RC1.A:PM2026-03:g0"
MAX_LINES = 4096
MAX_CENTS = 10**12
MAX_BYTES = 1 << 20
TOKEN = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,47}")
DIGEST = re.compile(r"[0-9a-f]{64}")


def load(path, limit=MAX_BYTES):
    with path.open("rb") as stream:
        raw = stream.read(limit + 1)
    require(len(raw) <= limit, "oversize transportation input")
    return json.loads(raw.decode("utf-8"), object_pairs_hook=unique)


def validate(line):
    require(isinstance(line, dict) and line.keys() == {"id", "contract", "point", "gas_day", "cents"},
            "expected id, contract, point, gas_day and cents")
    require(all(isinstance(line[k], str) and TOKEN.fullmatch(line[k]) for k in ("id", "contract", "point")),
            "invalid receipt, contract or point identifier")
    require(isinstance(line["gas_day"], str)
            and re.fullmatch(r"2026-03-(0[1-9]|[12][0-9]|3[01])", line["gas_day"]),
            "expected a March 2026 gas day")
    require(type(line["cents"]) is int and 0 < line["cents"] <= MAX_CENTS, "invalid receipt cents")


def canonical(lines):
    require(isinstance(lines, list) and 1 <= len(lines) <= MAX_LINES,
            "expected 1..4096 transportation lines")
    for line in lines:
        validate(line)
    require(len({r["id"] for r in lines}) == len(lines), "duplicate receipt id")
    return sorted(lines, key=lambda row: row["id"])


def digest(tag, *parts):
    return tl.blake3_hex(encode([DOMAIN, tag, *parts]))


def leaf(row):
    return [1, row["cents"], digest("line", row)]


def branch(left, right):
    require(left[0] == right[0], "unequal peak heights")
    return [left[0] + right[0], left[1] + right[1], digest("branch", left, right)]


def summary(peaks):
    count = sum(p[0] for p in peaks)
    total = sum(p[1] for p in peaks)
    root = digest("peaks", *peaks)
    return dict(count=count, cents=total, root=root,
                debit=digest("leg", KEY, "131", "debit", count, total, root),
                credit=digest("leg", KEY, "489.2", "credit", count, total, root))


def fold(lines, receipt_id=None):
    """Produce largest-first perfect subtrees and optionally open one path."""
    rows = canonical(lines)
    index = None
    if receipt_id is not None:
        index = next((i for i, row in enumerate(rows) if row["id"] == receipt_id), None)
        require(index is not None, "unknown transportation receipt")
    peaks, siblings = [], []
    for i, row in enumerate(rows):
        node = leaf(row)
        while peaks and peaks[-1][0] == node[0]:
            left = peaks.pop()
            if index is not None and i - 2 * node[0] < index <= i:
                siblings.append(left if index > i - node[0] else node)
            node = branch(left, node)
        peaks.append(node)
    result = summary(peaks)
    if index is None:
        return result, None
    others, offset = [], 0
    for peak in peaks:
        if not offset <= index < offset + peak[0]:
            others.append(peak)
        offset += peak[0]
    proof = dict(format=DOMAIN, line=rows[index], index=index, count=len(rows),
                 siblings=siblings, peaks=others)
    require(rebuild(proof) == result, "receipt proof did not reproduce the summary")
    return result, proof


def check_node(node, size):
    require(isinstance(node, list) and len(node) == 3 and type(node[0]) is int and node[0] == size
            and type(node[1]) is int and size <= node[1] <= size * MAX_CENTS
            and isinstance(node[2], str) and DIGEST.fullmatch(node[2]), "invalid proof subtree")
    return node


def rebuild(proof):
    require(isinstance(proof, dict)
            and proof.keys() == {"format", "line", "index", "count", "siblings", "peaks"}
            and proof["format"] == DOMAIN, "unexpected transportation proof")
    validate(proof["line"])
    n, pos, siblings, others = (proof[k] for k in ("count", "index", "siblings", "peaks"))
    require(type(n) is int and 1 <= n <= MAX_LINES and type(pos) is int and 0 <= pos < n,
            "invalid receipt position")
    sizes = [1 << i for i in reversed(range(n.bit_length())) if n & (1 << i)]
    require(isinstance(others, list) and len(others) == len(sizes)-1 and isinstance(siblings, list),
            "unexpected peak count")
    peaks = []
    more = iter(others)
    offset = 0
    for size in sizes:
        if offset <= pos < offset + size:
            require(len(siblings) == size.bit_length()-1, "invalid sibling count")
            node = leaf(proof["line"])
            for height, other in enumerate(siblings):
                check_node(other, 1 << height)
                node = branch(other, node) if (pos-offset) & (1 << height) else branch(node, other)
            peaks.append(node)
        else:
            peaks.append(check_node(next(more), size))
        offset += size
    return summary(peaks)


def native(book, result):
    """Recreate FA external detail v1 and its single-chunk Workpaper commitment."""
    return native_pair(book, KEY, ("131", "489.2"), result["cents"], (result["debit"], result["credit"]))


def native_pair(book, key, accounts, cents, digests):
    """Encode one gross debit and one gross credit in the legal-entity dimension."""
    import monthly as m
    require(isinstance(book, str) and re.fullmatch("[a-f0-9]{32}", book), "bad FA book")
    bid = bytes.fromhex(book)

    def prefix(value):
        return struct.pack("<I", len(value)) + value

    day = (date.fromisoformat(m.DATE) - date(1970, 1, 1)).days
    header = (b"fa:external-subledger-detail:v1" + bid + prefix(b"fpline") + prefix(key.encode())
              + struct.pack("<iI", day, 2))
    entity = m.vertex(b"fa:vid:dimension-value:v1", bid, b"legal_entity", m.ENTITY.encode())
    rows = []
    for side, account, digest in zip((0, 1), accounts, digests, strict=True):
        # Native unit 0 is USD. Only the legal-entity dimension is present.
        rows.append(bytes.fromhex(digest) + m.vertex(b"fa:vid:account:v1", bid, account.encode())
                    + struct.pack("<BI", side, 0) + cents.to_bytes(16, "little", signed=True)
                    + struct.pack("<II", 1, 1) + entity)
    raw = header + b"".join(sorted(rows))
    require(len(raw) <= 4096, "expected a single FA Workpaper chunk")
    chunk = tl.blake3_hex(b"fa:doc:leaf:v1" + struct.pack("<QQ", 0, len(raw)) + raw)
    commit = tl.blake3_hex(b"fa:doc:v1" + struct.pack("<BQ", 21, len(raw)) + bytes.fromhex(chunk))
    oid = tl.blake3_hex(b"fa:oid:document:v1" + prefix(bid) + prefix(bytes.fromhex(commit)))
    return raw, commit, oid


def verify(proof, document_oid):
    """The caller supplies the document OID from FA, independently of the proof."""
    require(isinstance(proof, dict) and proof.keys() == {"book", "receipt"}, "invalid FA receipt proof")
    result = rebuild(proof["receipt"])
    _, _, oid = native(proof["book"], result)
    require(document_oid == oid, "receipt does not reproduce the trusted FA document")
    return result


def retain(directory, lines):
    rows = canonical(lines)
    raw = encode(rows)
    require(len(raw) <= MAX_BYTES, "oversize canonical transportation source")
    source = hashlib.sha256(raw).hexdigest()
    path = persist(directory / ("transport-" + source + ".json"), raw)
    result, _ = fold(rows)
    return path, dict(result, source_sha256=source)


def detail(rows, binding):
    require(len(rows) == 2 and [r["side"] for r in rows] == ["debit", "credit"]
            and [r["account"] for r in rows] == ["131", "489.2"], "unexpected transport legs")
    return [dict(r, source_digest=binding[r["side"]]) for r in rows]


def open_receipt(slot, receipt_id):
    """Recompute the source fold against the pinned dispatch after native reconciliation."""
    x = slot.expected
    require(x["key"] == KEY and "transport" in x, "expected a sourced March revenue slot")
    binding = x["transport"]
    raw = slot.transport_source()
    rows = json.loads(raw, object_pairs_hook=unique)
    result, proof = fold(rows, receipt_id)
    require(dict(result, source_sha256=hashlib.sha256(raw).hexdigest()) == binding,
            "receipt collection differs from original dispatch")
    # Independently reconstruct the two rows presented to FA, including their sides.
    import monthly as m
    gross = [m.leg("debit", "131", result["cents"]), m.leg("credit", "489.2", result["cents"])]
    expected = dict(batch_key=KEY, effective_date=m.DATE, feed="fpline", rows=detail(gross, result))
    require(hashlib.sha256(encode(expected)).hexdigest() == x["detail_sha256"],
            "source totals or digests differ from posted detail")
    opened = dict(book=x["book"], receipt=proof)
    evidence, = x["evidence"]
    require(verify(opened, evidence["document_oid"]) == result, "receipt does not match FA")
    return opened


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--proof", required=True, type=Path)
    parser.add_argument("--document-oid", required=True, help="trusted document_oid from FA verify-feed")
    args = parser.parse_args()
    proof = load(args.proof, 16384)
    result = verify(proof, args.document_oid)
    print(json.dumps(dict(receipt=proof["receipt"]["line"], summary=result,
                          document_oid=args.document_oid, simulation=True), sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, RecursionError) as exc:
        sys.exit(f"Receipt verification failed: {exc}")
