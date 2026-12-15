"""Compare two March receipt sets and verify the complete change against two FA documents."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

import transport as t
from fa_process import FeedSlot, encode, require, save, unique

FORMAT = "fpline.transport.revision.v1"
LIMIT = 4 * t.MAX_BYTES


def difference(book, original, revised):
    """Share a subtree only if both receipt orders have it at a valid boundary."""
    old = {r["id"]: r for r in t.canonical(original)}
    new = {r["id"]: r for r in t.canonical(revised)}
    steps = []
    left = right = 0
    for key in sorted(old.keys() | new.keys()):
        a, b = old.get(key), new.get(key)
        left += int(a is not None)
        right += int(b is not None)
        if a != b:
            steps.append(dict(before=a, after=b))
            continue
        node = t.leaf(a)
        while steps and "same" in steps[-1] and steps[-1]["same"][0] == node[0]:
            span = 2 * node[0]
            if left % span or right % span:
                break
            node = t.branch(steps.pop()["same"], node)
        steps.append(dict(same=node))
    require(any("before" in step for step in steps), "no transportation changes")
    return dict(format=FORMAT, book=book, steps=steps)


def append(peaks, count, node):
    size = node[0]
    require(count % size == 0 and count + size <= t.MAX_LINES, "misaligned or oversized receipt range")
    while peaks and peaks[-1][0] == node[0]:
        node = t.branch(peaks.pop(), node)
    peaks.append(node)
    return count + size


def verify(proof, original_oid, revised_oid):
    """An unchanged range contributes the identical sum and hash to both roots."""
    require(isinstance(proof, dict) and proof.keys() == {"format", "book", "steps"}
            and proof["format"] == FORMAT and isinstance(proof["steps"], list)
            and 1 <= len(proof["steps"]) <= 2 * t.MAX_LINES and original_oid != revised_oid,
            "invalid revision proof or anchors")
    before, after = [], []
    left = right = same = 0
    prior_id = ""
    edits = []
    amounts = {k: {} for k in ("contract", "point", "gas_day")}
    for step in proof["steps"]:
        require(isinstance(step, dict), "invalid revision step")
        if step.keys() == {"same"}:
            node = step["same"]
            require(isinstance(node, list) and len(node) == 3 and type(node[0]) is int
                    and 1 <= node[0] <= t.MAX_LINES and node[0].bit_count() == 1,
                    "invalid shared range")
            t.check_node(node, node[0])
            left = append(before, left, node)
            right = append(after, right, node)
            same += node[0]
            continue
        require(step.keys() == {"before", "after"}, "unexpected revision fields")
        a, b = step["before"], step["after"]
        require(a != b, "unchanged receipt presented as an edit")
        for line, sign in ((a, -1), (b, 1)):
            if line is not None:
                t.validate(line)
                for field, totals in amounts.items():
                    value = line[field]
                    totals[value] = totals.get(value, 0) + sign * line["cents"]
        key = (a or b)["id"]
        require(key > prior_id and (not a or not b or a["id"] == b["id"]),
                "duplicate, unsorted or mismatched receipt edit")
        prior_id = key
        if a:
            left = append(before, left, t.leaf(a))
        if b:
            right = append(after, right, t.leaf(b))
        edits.append(dict(id=key, kind="added" if not a else "removed" if not b else "changed",
                          delta_cents=(b["cents"] if b else 0) - (a["cents"] if a else 0),
                          before=a, after=b))
    require(left and right and edits, "missing original, revision or changes")
    old, new = t.summary(before), t.summary(after)
    for stats, oid in ((old, original_oid), (new, revised_oid)):
        require(t.native(proof["book"], stats)[2] == oid, "revision does not reproduce FA documents")
    delta = new["cents"] - old["cents"]
    require(all(sum(v.values()) == delta for v in amounts.values())
            and sum(row["delta_cents"] for row in edits) == delta, "unexplained revenue residual")
    return dict(book=proof["book"], units="USD cents", original=old, revised=new,
                original_oid=original_oid, revised_oid=revised_oid, unchanged=same, edits=edits,
                delta_cents=delta, allocation_deltas=amounts)


def reconcile(slot, receipt, proof, *, verifier=None, checkpoint_key=None):
    """Read both anchors from the recovered book. Do not trust a local close report."""
    dispatch = slot.expected
    vid = dispatch["entry"]
    require(dispatch["key"] == t.KEY and "transport" in dispatch and vid == receipt["vid"],
            "revision requires the original transportation dispatch")
    # FeedSlot.recover already checked the original document against verify-feed.
    original, = dispatch["evidence"]
    event, evidence = slot.read("explain", "evidence", vid)
    require(event == "evidence_explained" and evidence["class"] == "Original"
            and evidence["satisfied"] is True and evidence["entry"] == vid
            and evidence["proposal_digest"] == dispatch["proposal_digest"]
            and all(evidence[k] == receipt[k] for k in ("entry_digest", "recorded_at"))
            and len(evidence["documents"]) == len(evidence["supplements"]) == 1,
            "expected one original source and one revision supplement")
    source, = evidence["documents"]
    supplement, = evidence["supplements"]
    closure = evidence["closure"]
    require(source["role_name"] == "Source" and all(source[k] == original[k] for k in ("document_oid", "doc_commit"))
            and supplement["recorded_at"] > receipt["recorded_at"] and len(supplement["documents"]) == 1
            and closure["original_digest"] != closure["digest"], "unexpected original revenue evidence")
    support, = supplement["documents"]
    require(support["role"] == "Support" and any(
        member["kind"] == "supplement" and member["vid"] == supplement["supplement_vid"]
        and member["digest"] == supplement["body_digest"] for member in closure["members"])
        and any(member["kind"] == "supplement_document" and member["role"] == "Support"
                and member["digest"] == support["document_oid"] for member in closure["members"]),
        "corrected workpaper missing from evidence closure")
    checked = verify(proof, source["document_oid"], support["document_oid"])
    require(checked["book"] == dispatch["book"]
            and all(dispatch["transport"][k] == v for k, v in checked["original"].items()),
            "proof differs from the original transportation dispatch")
    event, document = slot.read("document", "read", support["document_oid"])
    raw, commit, oid = t.native(checked["book"], checked["revised"])
    require(event == "document_read" and document["view"] == "full" and document["kind"] == "Workpaper"
            and document["grade"] == "AgentUpload" and document["oid"] == oid
            and document["doc_commit"] == support["doc_commit"] == commit
            and bytes.fromhex(document["bytes_hex"]) == raw, "different supplemental workpaper")
    import settlement
    result = dict(checked, entry=vid, supplement=supplement, original_closure=closure["original_digest"],
                  revised_closure=closure["digest"])
    result["settlement"] = settlement.reconcile(slot, receipt, result, verifier=verifier,
                                              checkpoint_key=checkpoint_key)
    return result


def prepare(book, ledger, corrected, source, native, compiler):
    """Check both roots and the revised native bytes before dispatching any feed."""
    import monthly as m
    proof = difference(book.id, ledger, corrected)
    original = source["transport"]
    before = book.directory / ("transport-" + original["source_sha256"] + ".json")
    after, revised = t.retain(book.directory, corrected)
    rows = [m.leg("debit", "131", revised["cents"]), m.leg("credit", "489.2", revised["cents"])]
    detail = dict(batch_key=t.KEY, effective_date=m.DATE, feed="fpline", rows=t.detail(rows, revised))
    file = save(book.directory / "revised-transport.json", detail)
    binary = file.with_suffix(".bin")
    preview = book.one("subledger", "detail", "--input", file, "--out", binary,
                       event="external_subledger_detail")
    raw, commit, oid = t.native(book.id, revised)
    require(preview["batch_key"] == native["batch_key"] == t.KEY
            and binary.read_bytes() == raw == bytes.fromhex(preview["bytes"])
            and preview["document_oid"] == oid and preview["doc_commit"] == commit
            and preview["summary_legs"] == preview["detail_rows"] == 2,
            "revised detail did not reproduce the native workpaper")
    proof_path = save(book.directory.parent / "revision-proof.json", proof)
    report = verify(t.load(proof_path, LIMIT), native["document_oid"], oid)
    for name, stats in (("original", original), ("revised", revised)):
        require(all(stats[k] == v for k, v in report[name].items()), "source differs from proof")
    if compiler:
        signed_inputs = m.compiler_call(compiler, "transport-revision", before, after)
        require(signed_inputs == {name: report[name] for name in ("original", "revised")},
                "Rust and Python disagree on the original or revised receipt set")
    return dict(paths=(before, after), binary=binary, commit=commit, report=report,
                source_hashes=(original["source_sha256"], revised["source_sha256"]))


def original_slot(book, original):
    vid = original["entry"]
    pending = (book.directory / (vid + ".pending")).read_bytes()
    require(t.tl.blake3_hex(pending) == original["pending_blake3"], "wrong original dispatch")
    intent = json.loads(pending, object_pairs_hook=unique)
    require(intent["key"] == t.KEY and intent["entry"] == vid and intent["book"] == book.id,
            "wrong revenue feed")
    return FeedSlot(book.binary, book.directory, intent)


def attach(book, prepared, original):
    """Append evidence after close. The original entry and feed must still replay."""
    import monthly as m
    report = prepared["report"]
    vid = original["entry"]
    slot = original_slot(book, original)
    receipt, created = slot.recover("operator")
    require(not created, "original revenue must already be reconciled")
    command = ("explain", "evidence", vid)
    prior = book.one(*command, event="evidence_explained")
    document, = prior["documents"]
    require(prior["entry"] == vid and prior["entry_digest"] == receipt["entry_digest"]
            and prior["recorded_at"] == receipt["recorded_at"] and prior["class"] == "Original"
            and prior["satisfied"] is True and prior["supplements"] == []
            and prior["closure"]["digest"] == prior["closure"]["original_digest"]
            and document["role_name"] == "Source" and document["document_oid"] == report["original_oid"],
            "unexpected original revenue citations")
    for path, pin in zip(prepared["paths"], prepared["source_hashes"], strict=True):
        require(not path.is_symlink() and hashlib.sha256(path.read_bytes()).hexdigest() == pin,
                "transportation source changed since preflight")
    file = prepared["binary"]
    raw, commit, oid = t.native(book.id, report["revised"])
    require(file.read_bytes() == raw and oid == report["revised_oid"] and commit == prepared["commit"],
            "changed revision workpaper")
    doc, review = m.upload(book, file, "application/vnd.franken.subledger-detail.v1")
    require(doc["oid"] == oid and doc["doc_commit"] == commit and doc["already_recorded"] is False,
            "incorrect revision document")
    read = book.one("document", "read", oid, event="document_read")
    require(read["oid"] == oid and read["doc_commit"] == commit and read["view"] == "full"
            and read["kind"] == "Workpaper" and read["grade"] == "AgentUpload"
            and bytes.fromhex(read["bytes_hex"]) == raw, "FA retained different revision bytes")
    args = ("document", "attach", vid, "--evidence", oid + ":Support")
    added = book.one(*args, event="evidence_attached")
    require(added["already_recorded"] is False and added["entry"] == vid
            and added["entry_digest"] == receipt["entry_digest"]
            and added["documents"] == [dict(document_oid=oid, doc_commit=commit, role="Support")],
            "attachment targets a different document or entry")
    again = book.one(*args, event="evidence_attached")
    require(again == dict(added, already_recorded=True), "duplicate evidence supplement")
    current = book.one(*command, event="evidence_explained")
    supplement, = current["supplements"]
    require(all(current[k] == prior[k] for k in ("entry", "entry_digest", "recorded_at", "proposal_digest",
                                                 "documents", "class", "satisfied"))
            and all(supplement[k] == added[k] for k in ("body_digest", "supplement_vid", "documents", "recorded_at"))
            and current["closure"]["original_digest"] == prior["closure"]["digest"]
            and current["closure"]["digest"] != prior["closure"]["digest"],
            "supplement changed the original or is absent from the evidence closure")
    require(slot.recover("operator") == (receipt, False), "original feed changed after attachment")
    return dict(report, entry=vid, review=review, supplement=supplement, original_receipt=receipt,
                original_closure=prior["closure"]["digest"], revised_closure=current["closure"]["digest"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--proof", type=Path, required=True)
    parser.add_argument("--original-oid", required=True, help="trusted verify-feed document_oid")
    parser.add_argument("--revised-oid", required=True, help="trusted supplemental Workpaper document_oid")
    args = parser.parse_args()
    report = verify(t.load(args.proof, LIMIT), args.original_oid, args.revised_oid)
    print(json.dumps(report, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, RecursionError) as exc:
        sys.exit(f"Transportation comparison failed: {exc}")
