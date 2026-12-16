"""BD-196. Keep observed CLI checks separate from FA admission and trigger eligibility."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
import os
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import time

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
SAT = ROOT / "satellites/fpline-fa-conformance"
sys.path.insert(0, str(SAT))
import monthly as m
import basis
import closing
import downstream
import page700
import recovery
import revision as revisions
import settlement
import transport
from fa_process import (
    FA_EXITS, check_envelope,
    ChartRefused, Executable, FeedSlot, Refusal, encode, persist, require, save, unique, verify_signed_input,
)

GATE = "INT-FA-PL-001"
ROWS = [f"FA-ACC-{i:02}" for i in range(1, 14)] + [f"FA-ACC-PL-{i}" for i in range(14, 20)]
RECOVERY_FAULTS = {"42": "lost_reply", "43": "late_commit"}
CONTRACT_EXPECTED = dict(version=1, registered_exits=8, success=0, usage=2, environment=4, replays=3)
ERRORS = (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError)
CLOSE_EXPECTED = dict(original="FA-REF-010", unapproved="FA-REF-012", changed_amount="FA-REF-016",
                      regulatory_operating_income=-123, gaap_pretax=-123, additional_tax_depreciation=31,
                      tax_income=-154, cash_operating_surplus=0, loss_pretax=-123, presentation_pretax=-123,
                      replayed=3, signed_adjustments=1)
# FA external detail v1. A March feed has a 61-byte key, a six-byte feed
# name, and one legal-entity dimension per source line.
DETAIL_HEADER = len(b"fa:external-subledger-detail:v1") + 16 + 4 + 6 + 4 + 61 + 4 + 4
DETAIL_ROW = 32 + 16 + 1 + 4 + 16 + 4 + 4 + 16
DETAIL_EXPECTED = dict(sources=64, summary_legs=2, mismatches_caught=3,
                       bytes_64=DETAIL_HEADER + 64 * DETAIL_ROW,
                       bytes_86=DETAIL_HEADER + 86 * DETAIL_ROW,
                       bytes_88=DETAIL_HEADER + 88 * DETAIL_ROW,
                       bytes_128=DETAIL_HEADER + 128 * DETAIL_ROW,
                       max_bytes=8192, oversize="FA-REF-192", single_leg="FA-REF-192", exit_129=2)
INTAKE_EXPECTED = dict(generated_intake="FA-REF-084", unreviewed_feed="FA-REF-192",
                       grade="AgentUpload", reviewed_sources=1)
TRANSPORT_EXPECTED = dict(receipts=1003, cents=125_000_000, native_rows=2, gross_legs=2,
                          native_bytes=316, recovered=1, opened=1, substitutions_refused=4,
                          raw_rows=86, matching_reports=11)
CROSS_BOOK_EXPECTED = dict(books=7, reconciliations=6, rules=12, accounts=68,
                           journal_rows=24, stale_parents_refused=3)
REPLAY_EXPECTED = dict(receipts=1003, readers=2, new_receipts=0, wrong_pins_refused=2,
                       books=7, reconciliations=6, accounts=68, journal_rows=24,
                       cash=-123, pretax=-246, illustrative_tax=-277, extra_depreciation=31)
REVISION_EXPECTED = {
    "transfer": dict(edits=2, unchanged=1001, signed=0, cash=0, operating=0, pretax=0, taxable=0,
                     later_entries=0, gross_accounts=0, portable_rows=20, checkpoints=3),
    "refund": dict(edits=1, unchanged=1002, signed=1, cash=-123, operating=-246, pretax=-246, taxable=-277,
                   later_entries=2, gross_accounts=4, portable_rows=20, checkpoints=3),
    "increase": dict(edits=2, unchanged=1002, signed=1, cash=456, operating=456, pretax=456, taxable=456,
                     later_entries=1, gross_accounts=2, portable_rows=20, checkpoints=3),
}


def transport_lines():
    """A non-power-of-two month with repeat amounts and multiple peaks."""
    q, r = divmod(125_000_000, 1003)
    return [dict(id=f"RCPT-{i:04d}", contract=f"K-{i%37:03d}", point=f"PL-{i%7}",
                 gas_day=f"2026-03-{i%31+1:02d}", cents=q + int(i < r))
            for i in reversed(range(1003))]


def compare_reports(raw, summarized):
    """Compare business results, excluding book-specific identifiers and digests."""
    require(raw["book"] != summarized["book"], "comparison requires two distinct FA books")
    reports = ("certificate.trial", "analysis", "tax.net_cents", "basis.loss.net", "basis.presentation.net")
    paths = (*reports, *("close." + path for path in reports), "close.change")
    for path in paths:
        left, right = raw, summarized
        for name in path.split("."):
            left, right = left[name], right[name]
        require(left and encode(left) == encode(right), f"source grouping changed {path}")
    return len(paths)


def transport_coverage(directory, result, fa, baseline):
    require(result["mode"] == "outbox-differential" and result["differential_episodes"] == 1,
            "transport reconciliation requires a signed month")
    first = result["first"]
    require(baseline["mode"] == result["mode"] and baseline["fa"] == result["fa"]
            and baseline["compiler"] == result["compiler"] and baseline["entries"] == result["entries"] == 4,
            "source comparison requires the same pins and all four signed feeds")
    raw, = [r for r in baseline["first"]["feeds"] if r["batch_key"] == transport.KEY]
    matches = compare_reports(baseline["first"], first)
    binding = first["transport"]
    revenue, = [r for r in first["feeds"] if r["batch_key"] == transport.KEY]
    vid = revenue["entry"]
    dispatch = (directory / (vid + ".pending")).read_bytes()
    require(vid == binding["entry"] == first["recovery"][0]["entry"]
            and tl.blake3_hex(dispatch) == binding["pending_blake3"] == first["recovery"][0]["pending_blake3"]
            and first["close"]["posting"]["state"] == "Closed", "missing original transport pin")
    intent = json.loads(dispatch, object_pairs_hook=unique)
    require("signed_input" in intent and intent["transport"]["root"] == binding["root"],
            "missing signed monthly commitment")
    slot = FeedSlot(fa, directory, intent)
    receipt, created = slot.recover("operator")
    correction = first["close"]["posting"]["receipt"]
    require(not created and receipt["vid"] == vid and receipt["recorded_at"] < correction["recorded_at"],
            "receipt changed after close")
    kind, feed = slot.read("subledger", "verify-feed", vid)
    require(kind == "external_subledger_reconciled" and feed["reconciled"] is True
            and feed["document_oid"] == revenue["document_oid"], "native workpaper changed")
    proof = transport.open_receipt(slot, "RCPT-0520")
    file = save(directory / "transport-proof.json", proof)
    opened = transport.load(file, 16384)
    checked = transport.verify(opened, feed["document_oid"])
    require(opened["receipt"]["line"] == next(l for l in transport_lines() if l["id"] == "RCPT-0520")
            and all(checked[k] == binding[k] for k in checked)
            and checked["cents"] == first["analysis"]["investor"]["transport_revenue"],
            "incorrect receipt or reported revenue")
    refused = 0
    for field in ("amount", "sibling", "index", "book"):
        altered = deepcopy(opened)
        value = altered["receipt"]
        if field == "amount":
            value["line"]["cents"] += 1
        elif field == "sibling":
            value["siblings"][0][1] += 1
        elif field == "index":
            value["index"] += 1
        else:
            altered["book"] = first["close"]["tax"]["book"]
        try:
            transport.verify(altered, feed["document_oid"])
        except Refusal:
            refused += 1
        else:
            raise Refusal("altered transport proof accepted")
    measured = dict(receipts=checked["count"], cents=checked["cents"], native_rows=feed["detail_rows"],
                    gross_legs=len(feed["summary_legs"]), native_bytes=revenue["encoded_bytes"],
                    recovered=int(not created), opened=int(opened == proof), substitutions_refused=refused,
                    raw_rows=raw["detail_rows"], matching_reports=matches)
    require(measured == TRANSPORT_EXPECTED, "incomplete transportation check")
    return measured


def revised_lines(case):
    rows = transport_lines()
    if case == "transfer":
        # Shift a cent between different contracts and reassign the receiving point.
        rows[0]["cents"] -= 1
        rows[-1].update(cents=rows[-1]["cents"] + 1, point="PL-222")
    elif case == "refund":
        rows[0]["cents"] -= 123
    else:
        require(case == "increase", "unknown revision")
        rows[0].update(id="RCPT-1003", cents=rows[0]["cents"] + 456)
    return rows


def downstream_coverage(slot, result, checked, verifier):
    pin = result["month_blake3"]
    try:
        downstream.retained(slot, ("0" if pin[0] != "0" else "1") + pin[1:], checked)
    except Refusal as exc:
        require(str(exc) == "wrong retained month pin", "month substitution failed elsewhere")
    else:
        raise Refusal("different retained month accepted")
    recovered = downstream.recover(slot, checked, pin, verifier)
    first = result["first"]
    latest = first["close"]
    require(recovered["change"] == latest["change"] and recovered["month_blake3"] == pin
            and recovered["before"]["tax"]["parent"] == first["certificate"]["oid"]
            and recovered["original_trial"]["digest"] == first["offline"]["digest"],
            "wrong original tax stock or recovered income")
    cash = recovered["movements"]["tax"]["131"]
    require(cash["basis_inputs"] == -(basis.DEFAULTS["deferral"] + basis.DEFAULTS["premium"])
            and cash["regulatory_adjustment"] == latest["change"]["cash_operating_surplus"]
            and cash["journal_adjustment"] == 0, "earlier basis inputs attributed to cash correction")
    refused = 0
    for label, view in recovered["after"].items():
        require(view["parent"] == latest["certificate"]["oid"], "adjustment not anchored on corrected March")
        # Re-query the real FA layer against its predecessor's genuine but stale certificate.
        source = "march" if label == "tax" else "extended"
        directory = slot.directory.parent / ("adjusted-" + label)
        raw = slot.binary.run(["recon", "book-to-book", "--period", m.PERIOD, "--parent-book", slot.path,
                               "--parent-certificate", slot.directory / (source + ".cert"),
                               "--book", directory / "book", "--via", "direct", "--json"], directory)
        event = json.loads(raw.stdout, object_pairs_hook=unique)
        prior = first["certificate"] if label == "tax" else first["basis"]["parent"]["report"]
        message = (f"parent book {slot.id} is at known-at {prior['known_at']}, which supersedes "
                   f"layer anchor {latest['certificate']['known_at']}; propagate parent restatement first")
        require(event["v"] == 1 and event["event"] == "error" and event["authority"]["principal"] == "operator"
                and event["book"] in (None, view["book"]) and raw.returncode == event["data"]["exit"] == 3
                and event["data"]["refusal_id"] == "FA-REF-194" and event["data"]["message"] == message,
                f"unexpected stale parent disposition for {label}")
        refused += 1
    views = [view for stage in ("before", "after") for view in recovered[stage].values()]
    observed = dict(books=recovered["books"], reconciliations=len(views), stale_parents_refused=refused,
                    rules=sum(len(v["rules"]) for v in views), accounts=sum(v["accounts"] for v in views),
                    journal_rows=sum(v["portable"]["rows"] for v in views))
    require(observed == CROSS_BOOK_EXPECTED, "incomplete cross-book recovery")
    return observed


def revision_coverage(root, result, fa, case, verifier):
    require(result["mode"] == "outbox-differential" and result["differential_episodes"] == 1
            and result["entries"] == 4, "revision requires a signed month")
    first = result["first"]
    latest = first["close"]
    report = latest["revision"]
    directory = root / "episode-00/regulatory"
    vid = first["transport"]["entry"]
    pending = (directory / (vid + ".pending")).read_bytes()
    intent = json.loads(pending, object_pairs_hook=unique)
    require(tl.blake3_hex(pending) == first["transport"]["pending_blake3"] and "signed_input" in intent
            and report["entry"] == vid and report["original"]["root"] == intent["transport"]["root"],
            "revision detached from original signed receipts")
    slot = FeedSlot(fa, directory, intent)
    require(slot.recover("operator") == (report["original_receipt"], False), "changed original posting")
    kind, feed = slot.read("subledger", "verify-feed", vid)
    event, evidence = slot.read("explain", "evidence", vid)
    require(kind == "external_subledger_reconciled" and feed["reconciled"] is True
            and event == "evidence_explained" and evidence["entry"] == vid
            and evidence["supplements"] == [report["supplement"]]
            and evidence["closure"]["original_digest"] == report["original_closure"]
            and evidence["closure"]["digest"] == report["revised_closure"] != report["original_closure"],
            "missing or duplicated revision evidence")
    support, = evidence["supplements"][0]["documents"]
    proof = transport.load(directory.parent / "revision-proof.json", revisions.LIMIT)
    key = first["offline"]["public_key"]
    checked = revisions.reconcile(slot, report["original_receipt"], proof, verifier=verifier, checkpoint_key=key)
    require(support["role"] == "Support" and checked["original_oid"] == feed["document_oid"]
            and checked["revised_oid"] == support["document_oid"]
            and all(report[k] == v for k, v in checked.items())
            and checked["original"] == transport.fold(transport_lines())[0]
            and checked["revised"] == transport.fold(revised_lines(case))[0],
            "two-document proof differs from submitted receipts")
    settled = checked["settlement"]
    paired = settled["portable"]
    later = [p["receipt"]["vid"] for p in (latest["posting"], report["posting"]) if p]
    require(settled["parent"]["later_entries"] == later
            and settled["parent"]["status"] == ("SupersededBy" if later else "Current")
            and settled["current"]["oid"] == latest["certificate"]["oid"]
            and settled["current"]["status"] == "Current"
            and settled["checkpoints"]["oid"] == latest["offline"]["checkpoint"]
            and paired["parent"]["digest"] == first["basis"]["parent"]["offline"]["digest"]
            and paired["current"]["digest"] == latest["offline"]["digest"]
            and paired["public_key"] == key and paired["verifier"] == verifier.pin,
            "native certificate history or portable balances changed at restart")
    if case == "refund":
        # Use another real FA book's key. A valid receipt from this book must still fail.
        other_key = latest["tax"]["offline"]["public_key"]
        require(key != other_key, "expected distinct native signing keys")
        try:
            settlement.portable(slot, "adjusted", settled["current"], latest["certificate"]["trial"],
                                verifier, other_key)
        except Refusal as exc:
            require(str(exc) == "offline verification failed", "wrong-key control missed the verifier")
        else:
            raise Refusal("foreign checkpoint key accepted")
        # Reject a substituted approval even when the source and posted legs match.
        fix = settled["revenue"]
        _, entry = slot.read("entry", "show", fix["entry"])
        _, explanation = slot.read("explain", "evidence", fix["entry"])
        _, detail = slot.read("explain", "entry", fix["entry"])
        approval, = [r for r in explanation["closure"]["members"] if r["kind"] == "approval"]
        approval["recorded_at"] = entry["recorded_at"]
        try:
            settlement.approval_evidence(explanation, entry, detail["evidence"][0])
        except Refusal:
            pass
        else:
            raise Refusal("approval after posting accepted")
    altered = deepcopy(proof)
    del altered["steps"][next(i for i, step in enumerate(proof["steps"]) if "before" in step)]
    try:
        revisions.reconcile(slot, report["original_receipt"], altered)
    except Refusal:
        pass
    else:
        raise Refusal("recovered a revision with a missing edit")
    delta = checked["delta_cents"]
    posting = report["posting"]
    count = 0
    last = report["supplement"]["recorded_at"]
    if case == "transfer":
        require(delta == 0 and posting is latest["posting"] is None
                and checked["allocation_deltas"]["contract"] == {"K-003": -1, "K-000": 1}
                and latest["certificate"]["trial"] == first["basis"]["parent"]["report"]["trial"]
                and not (directory / "transport-adjustment").exists(), "allocation created a journal change")
    else:
        require(posting["state"] == "Closed" and posting["controller"] == closing.CONTROLLER
                and posting["original"] == vid and posting["key"] != transport.KEY
                and posting["receipt"]["vid"] == m.entry(first["book"], posting["key"])
                and posting["receipt"]["recorded_at"] == posting["approval"]["recorded_at"] + 1 > last
                and posting["refusals"] == {k: CLOSE_EXPECTED[k] for k in ("original", "unapproved", "changed_amount")},
                "missing native closed-period controls")
        if case == "refund":
            require(latest["posting"]["receipt"]["recorded_at"] < last
                    and latest["posting"]["receipt"]["vid"] != posting["receipt"]["vid"]
                    and latest["posting"]["shadow"]["basis_state"] == "ShadowUncertified",
                    "overlapping depreciation and revenue adjustments")
        last = posting["receipt"]["recorded_at"]
        path = directory / "transport-adjustment"
        packet = json.loads((path / "adjustment-packet.json").read_bytes(), object_pairs_hook=unique)
        paper = tl.blake3_hex((path / "catch-up-source.json").read_bytes())
        args = posting["key"], delta, posting["approval"], paper, checked
        doc = closing.check_shadow(packet, *args)
        require((path / "adjustment.outbox").read_bytes() == encode(doc)
                and doc["body_digest"] == posting["shadow"]["source"]
                and packet["fold_digest"] == posting["shadow"]["fold_digest"], "revision outbox changed")
        count = len(packet["outbox"])
        for field, bad in (("evidence_refs", doc["body"]["evidence_refs"][::-1]),
                           ("entry_class", {"kind": "Original"}), ("principal_scope", "other")):
            altered = deepcopy(packet)
            altered["outbox"][0]["body"][field] = bad
            try:
                closing.check_shadow(altered, *args)
            except Refusal:
                continue
            raise Refusal("accepted substituted revision authority or receipts")
    change = latest["change"]
    require(latest["certificate"]["known_at"] == last and delta == change["cash_operating_surplus"]
            and change["gaap_pretax"] == change["loss_pretax"] == change["presentation_pretax"]
            and latest["replayed"] == [first["certificate"]["oid"], first["basis"]["parent"]["certificate"],
                                      latest["certificate"]["oid"]]
            and latest["offline"] and latest["tax"]["offline"]
            and all(latest["basis"][k]["offline"] for k in ("loss", "presentation")),
            "incomplete revised statement replay")
    measured = dict(edits=len(checked["edits"]), unchanged=checked["unchanged"], signed=count,
                    cash=change["cash_operating_surplus"], operating=change["regulatory_operating_income"],
                    pretax=change["gaap_pretax"], taxable=change["tax_income"],
                    later_entries=len(settled["parent"]["later_entries"]),
                    gross_accounts=len(settled["gross_changes"]), checkpoints=settled["checkpoints"]["states"],
                    portable_rows=paired["parent"]["rows"] + paired["current"]["rows"])
    require(measured == REVISION_EXPECTED[case], f"unexpected {case} result")
    return measured, downstream_coverage(slot, result, checked, verifier)


def probe(observed, expected):
    if any(value is not None and value != expected.get(k) for k, value in observed.items()):
        return "pin_mismatch"
    if not observed or any(observed.get(k) is None for k in expected):
        return "fa_unreachable"
    return None


def replay_blocker(observed, expected):
    # The documented reference commands do not depend on fad, the Rust
    # compiler or a scale sample. Never launch an unpinned executable.
    names = ("fa", "fa-verify")
    if not all(transport.DIGEST.fullmatch(expected.get(k) or "") for k in names):
        return "missing_replay_pins"
    return probe({k: observed.get(k) for k in names}, {k: expected[k] for k in names})


def check_exit_dictionary(data):
    rows = data["exit_codes"]
    require(isinstance(rows, list) and len(rows) == len(FA_EXITS)
            and all(isinstance(row, dict) and type(row.get("code")) is int
                    and isinstance(row.get("meaning"), str) and row["meaning"].strip() for row in rows)
            and {row["code"]: row.get("name") for row in rows} == FA_EXITS,
            "unexpected FA exit dictionary")
    return len(rows)


def contract_coverage(work, fa, pins):
    """FA-ACC-01. Check the advertised dictionary and replay three real process outcomes."""
    observed = dict(replays=0)
    for status, args in ((0, ["capabilities"]), (2, ["unknown-fpl-verb"]),
                         (4, ["tb", "--period", m.PERIOD, "--book", "absent-book"])):
        name = FA_EXITS[status]
        reply = fa.run([*args, "--json"], work)
        persist(work / f"contract-{name}.ndjson", reply.stdout)
        require(reply.returncode == status and reply.stdout.endswith(b"\n")
                and reply.stdout.count(b"\n") == 1, f"wrong {name} exit or framing")
        record = json.loads(reply.stdout, object_pairs_hook=unique)
        check_envelope(record, reply.returncode, "operator")
        require(record["book"] is None and record["coordinate"] is None
                and record["certificate"] is None, f"unexpected {name} book context")
        if status == 0:
            data = record["data"]
            require(record["event"] == "capabilities" and data["robot_mode"]["flag"] == "--json"
                    and data["stdout"] == "data" and data["stderr"] == "diagnostics",
                    "wrong FA robot protocol")
            observed["version"] = record["v"]
            observed["registered_exits"] = check_exit_dictionary(data)
        observed[name] = reply.returncode
        again = fa.run([*args, "--json"], work)
        require(again.returncode == reply.returncode and again.stdout == reply.stdout,
                f"{name} envelope changed on replay")
        observed["replays"] += 1
        pins["contract_" + name] = tl.blake3_bytes(reply.stdout)
    require(observed == CONTRACT_EXPECTED, "incomplete FA protocol comparison")
    return observed


def replay_clients(work, tools, pins):
    """Exercise the public commands across a restart, including the files an operator keeps."""
    base = work.resolve() / "reference"
    base.mkdir(mode=0o700)
    original = save(base / "march.json", transport_lines())
    correction = save(base / "refund.json", revised_lines("refund"))
    common = ["--scratch", base]
    for key, option in (("fa", "--fa"), ("fa-verify", "--verifier")):
        binary_path, _, digest = tools[key]
        common.extend([option, binary_path.resolve(strict=True), option + "-blake3", digest])
    # Give both clients the same digest implementation as the harness.
    # The stdlib fallback is retained on workers without b3sum.
    b3sum = shutil.which("b3sum")
    path = os.defpath if b3sum is None else os.pathsep.join([str(Path(b3sum).absolute().parent), os.defpath])

    def command(script, *args, refusal=None):
        try:
            proc = subprocess.run([sys.executable, "-B", SAT / script, *common, *args], cwd=base,
                                  stdin=subprocess.DEVNULL, capture_output=True, timeout=240,
                                  env={"HOME": str(base), "TMPDIR": str(base), "PATH": path,
                                       "PYTHONNOUSERSITE": "1", "LANG": "C", "TZ": "UTC"})
        except subprocess.TimeoutExpired as exc:
            mode = "b3sum" if b3sum else "stdlib"
            raise Refusal(f"{script} timed out after {exc.timeout}s using {mode} digests") from exc
        if refusal:
            require(proc.returncode == 1 and not proc.stdout
                    and proc.stderr.strip() == f"FA recovery unresolved, do not resubmit: {refusal}".encode(),
                    f"{script} failed to reject {refusal} at the intended step")
            return refusal
        if proc.returncode:
            detail = proc.stderr.decode("utf-8", "replace").strip().splitlines()
            tail = detail[-1][-120:] if detail else "no diagnostic"
            raise Refusal(f"{script} exit {proc.returncode}: {tail}")
        result = json.loads(proc.stdout, object_pairs_hook=unique)
        if script == "monthly.py":
            notice = f"Retain March BLAKE3 {result['month_blake3']} separately for recovery".encode()
            require(notice in proc.stderr.splitlines(), "monthly command omitted operator pin")
        return result

    result = command("monthly.py", "--reference", "--recovery", "--basis",
                     "--transport-ledger", original, "--transport-revision", correction,
                     "--late-depreciation-cents", "123")
    root, = base.glob("fa-month-*")
    episode = root / "episode-00"
    book = episode / "regulatory"
    month = result["month_blake3"]
    first = result["first"]
    require(result["mode"] == "fa-only" and result["admission"] == "NOT-RUN"
            and result["differential_episodes"] == 0 and result["independent_review"] is False
            and encode(result) == (root / "result.json").read_bytes()
            and encode(first) == (episode / "month.json").read_bytes()
            and tl.blake3_hex(encode(first)) == month, "reference command or archived month diverged")
    binding = first["transport"]
    pending = book / (binding["entry"] + ".pending")
    dispatch = binding["pending_blake3"]
    require(tl.blake3_hex(pending.read_bytes()) == dispatch and binding["cents"] == 125_000_000,
            "incorrect source or dispatch pin")
    args = ["--pending", pending, "--revision-proof", episode / "revision-proof.json",
            "--checkpoint-key", first["offline"]["public_key"]]

    def snapshot():
        return {path.name: (path.stat().st_ino, tl.blake3_file(str(path)))
                for path in book.iterdir() if path.suffix in (".pending", ".receipt")}

    def observe(d=dispatch, m_pin=month, refusal=None):
        return command("recovery.py", *args, "--pending-blake3", d, "--month-blake3", m_pin,
                       refusal=refusal)

    saved = snapshot()
    refused = [observe(month, dispatch, "wrong dispatch pin"),
               observe(dispatch, dispatch, "wrong retained month pin")]
    with ThreadPoolExecutor(max_workers=2) as pool:
        readers = [pool.submit(observe) for _ in range(2)]
        responses = [f.result() for f in readers]
    reply, other = responses
    require(encode(reply) == encode(other) and snapshot() == saved
            and reply["simulation"] is True and reply["independent_review"] is False
            and all(r["receipt_created"] is False for r in responses)
            and encode(reply["receipt"]) == pending.with_suffix(".receipt").read_bytes()
            and reply["receipt"]["vid"] == binding["entry"], "duplicate dispatch or inconsistent recovery")
    detail = reply["downstream"]
    views = [view for when in ("before", "after") for view in detail[when].values()]
    change = detail["change"]
    require(detail["month_blake3"] == month and change == first["close"]["change"]
            and change["loss_pretax"] == change["presentation_pretax"] == change["gaap_pretax"]
            and detail["movements"]["tax"]["131"] ==
            dict(before=87500000, basis_inputs=-11500004, regulatory_adjustment=-123,
                 journal_adjustment=0, after=75999873), "earlier scenario cash leaked into refund")
    measured = dict(receipts=binding["count"], readers=len(responses),
                    new_receipts=sum(r["receipt_created"] for r in responses),
                    wrong_pins_refused=len(refused), books=detail["books"], reconciliations=len(views),
                    accounts=sum(v["accounts"] for v in views),
                    journal_rows=sum(v["portable"]["rows"] for v in views),
                    cash=change["cash_operating_surplus"], pretax=change["gaap_pretax"],
                    illustrative_tax=change["tax_income"], extra_depreciation=change["additional_tax_depreciation"])
    require(measured == REPLAY_EXPECTED, f"incorrect recovered CLI effects {measured}")
    pins.update(reference_month="blake3:" + month, reference_dispatch="blake3:" + dispatch,
                reference_reply=tl.blake3_bytes(encode(reply)))
    save(base / "recovered.json", reply)
    return measured


def scale_trigger(post_ns):
    # The caller must supply a complete eligible release-build sample.
    if len(post_ns) != 10_000 or any(type(n) is not int or n < 0 for n in post_ns):
        return None
    return sorted(post_ns)[9899] > 2_000_000_000


def fit_trigger(accepted):
    return {True: None, False: "management_chart_with_mapped_ferc_account"}.get(accepted)


def admission(states):
    if any(states.get(r, {}).get("verdict") == "FAIL" for r in ROWS):
        return "FAIL"
    if all(states.get(r, {}).get("verdict") == "PASS" for r in ROWS):
        return "PASS"
    return "NOT-RUN"


def close_coverage(directory, result):
    require(result["mode"] == "outbox-differential" and result["differential_episodes"] == 1,
            "closed episode must have a signed outbox")
    first = result["first"]
    latest = first["close"]
    posting = latest["posting"]
    receipt = posting["receipt"]
    approval = posting["approval"]
    require(posting["state"] == "Closed" and posting["controller"] == closing.CONTROLLER
            and posting["original"] in first["entries"] and receipt["vid"] not in first["entries"]
            and receipt["vid"] == m.entry(first["book"], posting["key"])
            and receipt["recorded_at"] == latest["certificate"]["known_at"] == approval["recorded_at"] + 1
            and latest["replayed"] == [first["certificate"]["oid"], first["basis"]["parent"]["certificate"],
                                      latest["certificate"]["oid"]]
            and len(set(latest["replayed"])) == 3 and latest["tax_history"]["parent_change_refused"] == "FA-REF-194"
            and latest["tax"]["parent_certificate"] == latest["certificate"]["oid"]
            and latest["tax"]["offline"] and latest["tax"]["portable_source_digest"]
            and latest["offline"] and latest["basis"]["parent"]["certificate"] == latest["certificate"]["oid"]
            and all(latest["basis"][k]["offline"] for k in ("loss", "presentation")),
            "incomplete closed-period reconciliation")
    draft = json.loads((directory / "adjustment-packet.json").read_bytes(), object_pairs_hook=unique)
    proof = tl.blake3_hex((directory / "catch-up-source.json").read_bytes())
    doc = closing.check_shadow(draft, posting["key"], 123, approval, proof)
    require((directory / "adjustment.outbox").read_bytes() == encode(doc)
            and doc["body_digest"] == posting["shadow"]["source"]
            and draft["fold_digest"] == posting["shadow"]["fold_digest"], "changed adjusting outbox")
    for field, replacement in (("entry_class", {"kind": "Original"}), ("principal_scope", "other"),
                               ("entry_class", {"kind": "Adjusting", "approvals": []})):
        changed = deepcopy(draft)
        changed["outbox"][0]["body"][field] = replacement
        try:
            closing.check_shadow(changed, posting["key"], 123, approval, proof)
        except Refusal:
            continue
        raise Refusal("accepted substituted close authority")
    observed = dict(posting["refusals"], **latest["change"], replayed=len(latest["replayed"]),
                    signed_adjustments=len(draft["outbox"]))
    require(observed == CLOSE_EXPECTED, "wrong close controls or income deltas")
    return observed


def recovery_coverage(root, result, fa, daemon):
    """Reopen both slots after daemon shutdown and the final report."""
    require(result["mode"] == "outbox-differential" and result["differential_episodes"] == 1,
            "signed recovery episode required")
    first = result["first"]
    cases = first["recovery"]
    require(len(first["entries"]) == len(set(first["entries"])) == result["entries"] == 4
            and first["offline"]["checks"] > 0 and len(cases) == 2
            and cases[0]["recorded_at"] < cases[1]["recorded_at"] <= first["certificate"]["known_at"]
            and all(cases[0][k] != cases[1][k] for k in
                    ("trace", "plan_digest", "entry_digest", "certificate_digest")),
            "missing or duplicated interrupted posting")
    directory = root / "episode-00/regulatory"
    for i, case in enumerate(cases):
        expected = (["writer_finished", "client_reply_lost", "scope_conflict", "duplicate_fenced"]
                    if i == 0 else ["indeterminate", "scope_conflict", "duplicate_fenced", "writer_finished"])
        require(case["runtime"] == "LabRuntime" and case["seed"] == str(42+i)
                and len(set(case["oracles"])) == 12 and case["entry"] == first["entries"][i]
                and case["observations"] == expected + ["reconciled"],
                "incomplete recovery scenario")
        raw = (directory / (case["entry"] + ".pending")).read_bytes()
        require(tl.blake3_hex(raw) == case["pending_blake3"], "changed dispatch")
        intent = json.loads(raw, object_pairs_hook=unique)
        require("signed_input" in intent and intent["fad_pin"] == daemon.pin and intent["book"] == first["book"]
                and intent["entry"] == case["entry"]
                and m.entry(first["book"], intent["key"]) == case["entry"], "wrong posting key")
        receipt, created = FeedSlot(fa, directory, intent).recover("operator")
        require(not created and receipt["vid"] == case["entry"]
                and all(receipt[k] == case[k] for k in
                        ("plan_digest", "certificate_digest", "entry_digest", "recorded_at")),
                "recovery changed after daemon shutdown")
    return cases


def check_schedules(runs, cases):
    require(len(runs) == len(cases) == len(RECOVERY_FAULTS)
            and all({k: case[k] for k in run} == run
                    for run, case in zip(runs, cases, strict=True)),
            "recovered schedule differs from preflight")


def recovery_fields(pins, case):
    seed = case["seed"]
    require(seed in RECOVERY_FAULTS and case["runtime"] == "LabRuntime", "unregistered recovery case")
    return dict(inputs=dict(pins, lab_trace="blake3:" + case["trace"],
                            pending="blake3:" + case["pending_blake3"]),
                seed=dict(kind="lab", value=seed), decision="caught",
                fault={"class": RECOVERY_FAULTS[seed], "library": pins["mutation_library"],
                       "trial": 0, "control": ROWS[18]})


def check_recovery_log(records, cases):
    """Bind PL-19 to both reconciled dispatches. A preflight alone catches nothing."""
    start = records[0]["inputs"]
    digest = tl.blake3_file(str(SAT / "recovery.py"))
    require(start.get("mutation_library") == start.get("recovery") == digest,
            "V-10 recovery library pin mismatch")
    faults = [r for r in records if r["fault"] is not None or
              (r["step"].startswith("recovery.") and r["step"] != "recovery.preflight")]
    row = [r for r in records if r["step"] == "fa_acc_pl_19"]
    require(len(row) == 1 and (row[0]["verdict"] == "PASS") == bool(cases)
            and len(faults) == len(cases), "incomplete PL-19 evidence")
    if not cases:
        return
    require([c["seed"] for c in cases] == list(RECOVERY_FAULTS), "wrong PL-19 schedule pair")
    library = dict(library_digest=digest, classes={
        name: dict(trials=1, controls=[ROWS[18]]) for name in RECOVERY_FAULTS.values()})
    for r, case in zip(faults, cases, strict=True):
        seed = case["seed"]
        require(r["fault"] is not None and r["fault"]["class"] == RECOVERY_FAULTS[seed]
                and r["fault"]["control"] == ROWS[18]
                and r["step"] == "recovery." + seed and r["seed"] == dict(kind="lab", value=seed)
                and r["decision"] == "caught" and r["verdict"] == "PASS" and r["gate"] == GATE
                and r["inputs"].get("mutation_library") == r["inputs"].get("recovery") == digest
                and r["inputs"].get("lab_trace") == "blake3:" + case["trace"]
                and r["inputs"].get("pending") == "blake3:" + case["pending_blake3"],
                "recovery fault does not match reconciled dispatch")
        tl.validate_fault_against_library(r["fault"], library, start["mutation_library"], r["seq"])


def detail_coverage(book, directory, result):
    """Reconcile signed repeated receipts, then isolate the two native bounds."""
    require(result["mode"] == "outbox-differential" and result["differential_episodes"] == 1,
            "detail requires a signed outbox")
    first = result["first"]
    rev, = [f for f in first["feeds"] if ":fa.rev:" in f["batch_key"]]
    path = directory / rev["entry"]
    def read(ext):
        return json.loads(path.with_suffix(ext).read_bytes(), object_pairs_hook=unique)
    intent, detail = read(".pending"), read(".json")
    feed = read(".reconciled.json")["feed"]
    rows = detail["rows"]
    legs = feed["summary_legs"]
    require(len(first["feeds"]) == 4 and rev["entry"] == first["recovery"][0]["entry"]
            and "signed_input" in intent and rev["document_oid"] == feed["document_oid"]
            and rev["batch_key"] == detail["batch_key"] == feed["batch_key"]
            and rev["detail_rows"] == intent["detail_rows"] == feed["detail_rows"]
            == len(rows) == len({r["source_digest"] for r in rows}) == 64
            and rev["summary_legs"] == len(legs)
            and rev["encoded_bytes"] == path.with_suffix(".bin").stat().st_size
            and m.gross_legs(rows) == m.assumptions(0)["rev"], "recovered detail differs from input")
    m.check_summary(intent["legs"], legs)
    caught = 0
    for change in (dict(amount=m.usd(m.cents(legs[0]["amount"]) + 1)),
                   dict(side=legs[1]["side"]), dict(dimension_set=[])):
        try:
            m.check_summary(intent["legs"], [dict(legs[0], **change), *legs[1:]])
        except Refusal as exc:
            require(str(exc).startswith("FPLINE-REF-513:"), "unexpected summary refusal")
            caught += 1
        else:
            raise Refusal("accepted non-folding detail")

    # Use an independent scratch book. No upload or posting in these probes.
    expanded = rows + [dict(rows[i % 2], source_digest=tl.blake3_hex(encode(["limit", i])))
                       for i in range(64, 129)]
    require(len({r["source_digest"] for r in expanded}) == 129, "duplicate boundary source")
    def probe_detail(n, expected_exit):
        sample = expanded[:n] if n != 2 else [expanded[0], expanded[2]]
        file = save(book.directory / f"limit-{n}.json", dict(detail, rows=sample))
        out = file.with_suffix(".bin")
        args = ["subledger", "detail", "--input", file, "--out", out]
        if n == 129:
            # The CLI rejects the row count before binding the book envelope.
            reply = book.binary.run([*args, "--book", book.path, "--json"], book.directory)
            persist(file.with_suffix(".ndjson"), reply.stdout)
            envelope = json.loads(reply.stdout, object_pairs_hook=unique)
            d = envelope["data"]
            require(envelope["v"] == 1 and envelope["authority"]["principal"] == "operator"
                    and envelope["book"] is None and envelope["event"] == "error"
                    and reply.returncode == d["exit"] == expected_exit and d["class"] == "usage"
                    and d["refusal_id"] is None
                    and d["message"] == "external detail requires 1 through 128 source rows",
                    "row limit did not fail at parsing")
        elif expected_exit:
            d = book.one(*args, event="error", expected_exit=expected_exit)
            require(d["exit"] == expected_exit and d["refusal_id"] == d["refusal"]["code"] == "FA-REF-192",
                    "unexpected native detail refusal")
        else:
            d = book.one(*args, event="external_subledger_detail")
            require(d["detail_rows"] == n and d["summary_legs"] == 2
                    and d["encoded_bytes"] == out.stat().st_size <= d["max_encoded_bytes"]
                    and bytes.fromhex(d["bytes"]) == out.read_bytes(), "incomplete boundary detail")
        require(out.exists() == (expected_exit == 0), "incorrect workpaper publication")
        return d

    valid = probe_detail(86, 0)
    too_large = [probe_detail(n, 3)["refusal"] for n in (88, 128)]
    for refused in too_large:
        where = refused["where"]
        require(where["encoded_bytes"] > where["max_encoded_bytes"] == valid["max_encoded_bytes"],
                "unexpected posting bound")
    too_many = probe_detail(129, 2)
    single = probe_detail(2, 3)
    require("between 2 and 32 gross posting legs" in single["message"], "wrong non-folding refusal")
    observed = dict(sources=len(rows), summary_legs=len(legs), mismatches_caught=caught,
                    bytes_64=rev["encoded_bytes"], bytes_86=valid["encoded_bytes"],
                    bytes_88=too_large[0]["where"]["encoded_bytes"],
                    bytes_128=too_large[1]["where"]["encoded_bytes"],
                    max_bytes=valid["max_encoded_bytes"], oversize=too_large[1]["code"],
                    single_leg=single["refusal_id"], exit_129=too_many["exit"])
    require(observed == DETAIL_EXPECTED, "unexpected FA detail limits or encoding")
    return observed


def reason_coverage(result):
    require(result["mode"] == "outbox-differential" and result["differential_episodes"] == 1,
            "signed March episode required")
    report = result["first"]["basis"]
    require(report["tax_history"]["parent_change_refused"] == "FA-REF-194"
            and report["native_reason"] == basis.NATIVE and report["parent"]["offline"],
            "missing parent verification or tax isolation")
    seen = set()
    for name, expected in (("loss", basis.LOSS), ("presentation", basis.PRESENTATION)):
        layer = report[name]
        reasons = [row["reason"] for row in layer["rules"].values()]
        require(layer["offline"] and layer["portable_source_digest"]
                and sorted(reasons) == sorted(expected) and seen.isdisjoint(reasons),
                "incomplete or misplaced GAAP reason")
        seen.update(reasons)
    require(seen == set(m.REASONS) and len(seen) == report["pipeline_reasons"] == 5,
            "GAAP reason coverage differs from section 25.3")
    return len(seen)


def reject_basis_changes(directory, report):
    """Mutate actual FA responses. Never accept a test that rejects even the original."""
    loss = report["loss"]
    original = json.loads((directory / "loss/reconciliation.json").read_bytes(), object_pairs_hook=unique)
    entries = [dict(rule=oid, entry=row["entry"], changes=row["deltas"])
               for oid, row in loss["rules"].items()]

    def check(candidate):
        return basis.check_bridge(candidate, report["parent"], loss["book"], loss["known_at"], entries)

    require(check(original) == loss["net"], "saved bridge did not replay")
    for fault in ("missing", "duplicate", "swap", "cent", "other_layer", "stale", "bytes"):
        altered = deepcopy(original)
        by_code = {row["code"]: row for row in altered["rows"]}
        row = by_code["107"]
        if fault == "missing":
            row["explanations"].clear()
        elif fault == "duplicate":
            row["explanations"] *= 2
        elif fault == "swap":
            # Both adjustments have STAT-RECLASS. Swapping their documents
            # leaves every dollar amount and native classification unchanged.
            exp = row["explanations"][0]
            exp["rule_version_oid"] = by_code["182.3"]["explanations"][0]["rule_version_oid"]
        elif fault == "cent":
            row["layered_net"] = m.usd(m.cents(row["layered_net"]) + 1)
        elif fault == "other_layer":
            altered["layered_book_id"] = report["presentation"]["book"]
        elif fault == "stale":
            altered["parent_known_at"] -= 1
        else:
            altered["bytes"] = "00" + altered["bytes"][2:]
        try:
            check(altered)
        except Refusal:
            continue
        raise Refusal(f"accepted altered GAAP bridge ({fault})")


def scale_run(book, daemon, emit):
    """Explicit release lane only. Include the actual FA process and its reply in p99."""
    samples = []
    path = save(book.directory / "evidence.json", dict(kind="synthetic scale", cents=1))
    doc, _ = m.upload(book, path, "application/json")
    with daemon.writer(book):
        for i in range(1, 100_001):
            key = f"scale-{i}"
            intent = dict(idempotency_key=key, effective_date=m.DATE,
                          legs=[m.leg("debit", "403", 1), m.leg("credit", "108", 1)])
            file = save(book.directory / f"{key}.json", intent)
            start = time.monotonic_ns()
            result = book.binary.run(["post", "--intent", file, "--evidence", doc["oid"],
                                      "--book", book.path, "--json"], book.directory)
            samples.append(time.monotonic_ns() - start)
            record = json.loads(result.stdout, object_pairs_hook=unique)
            require(result.returncode == 0 and record["event"] == "posted"
                    and record["book"] == book.id and record["authority"]["principal"] == "operator"
                    and record["data"]["vid"] == m.entry(book.id, key), f"failed scale post {i}")
            if i in (1_000, 10_000, 100_000):
                p99 = sorted(samples)[i * 99 // 100 - 1]
                save(book.directory / f"post-{i}.json", dict(count=i, p99_ns=p99, post_ns=samples))
                emit(f"scale.n{i}", "PASS", measurement=(i, p99))
                if i == 10_000:
                    breached = scale_trigger(samples)
                    require(breached is not None, "incomplete scale measurement")
                    verdict = "FAIL" if breached else "PASS"
                    reason = "cap_certified_episodes_at_2500" if breached else None
                    emit("KILL-FA-SCALE", verdict, reason)
    m.certified(book, {"403": [100_000, 0], "108": [0, 100_000]})
    emit(ROWS[8], "FAIL" if p99 > 2_000_000_000 else "PASS",
         "p99_above_2s" if p99 > 2_000_000_000 else None)
    emit(ROWS[17], verdict, reason)


def binary(name):
    var = "FPLINE_" + name.replace("-", "_").upper()
    path = Path(os.environ.get(var) or shutil.which(name) or "/nonexistent")
    digest = tl.blake3_file(str(path))[7:] if path.is_file() and os.access(path, os.X_OK) else None
    return path, digest, os.environ.get(var + "_BLAKE3")


def batch_detail(book, i):
    rows = [m.leg("debit", "403", i), m.leg("credit", "108", i)]
    for n, row in enumerate(rows):
        row["source_digest"] = tl.blake3_hex(encode([i, n, row]))
    key = f"batch-{i}"
    file = save(book.directory / f"{i}.json",
                dict(feed="fpline", effective_date=m.DATE, batch_key=key, rows=rows))
    retained = book.directory / f"{i}.bin"
    detail = book.one("subledger", "detail", "--input", file, "--out", retained,
                      event="external_subledger_detail")
    require(detail["batch_key"] == key and bytes.fromhex(detail["bytes"]) == retained.read_bytes(),
            "unexpected batch workpaper")
    return retained, detail


def evidence_coverage(book):
    """A refused grade at intake cannot prove a refusal at promotion."""
    mime = "application/vnd.franken.subledger-detail.v1"
    generated, first = batch_detail(book, 400)
    denied, = book.call("document", "add", generated, "--kind", "Workpaper", "--grade", "Generated",
                        "--mime", mime, expected_exit=3)
    error = denied["data"]
    require(denied["coordinate"]["branch"] == "trunk" and error["exit"] == 3
            and error["refusal_id"] == error["refusal"]["code"] == "FA-REF-084"
            and "Generated" in error["message"], "unexpected Generated intake result")

    # A different source and key. Never retry the rejected upload under another grade.
    file, detail = batch_detail(book, 500)
    doc = m.retain_workpaper(book, file, mime)
    require(first["document_oid"] != detail["document_oid"] == doc["oid"]
            and doc["doc_commit"] == detail["doc_commit"] and doc["already_recorded"] is False
            and doc["recorded_at"] == denied["coordinate"]["known_at"] + 1,
            "wrong upload or side effect from refused intake")
    args = ("subledger", "feed", "--document", "D:" + doc["oid"], "--date", m.DATE,
            "--key", detail["batch_key"], "--dry-run")
    rejected, = book.call(*args, expected_exit=3)
    unreviewed = rejected["data"]
    require(rejected["coordinate"]["branch"] == "trunk"
            and rejected["coordinate"]["known_at"] == doc["recorded_at"] and unreviewed["exit"] == 3
            and unreviewed["refusal_id"] == unreviewed["refusal"]["code"] == "FA-REF-192"
            and "no independent Reviewed attestation" in unreviewed["message"],
            "unreviewed workpaper did not fail at review")
    review = m.review_workpaper(book, doc)
    plan = book.one(*args, event="plan")
    require(review["already_recorded"] is False and review["recorded_at"] == doc["recorded_at"] + 1
            and plan["snapshot_seq"] == review["recorded_at"]
            and plan["idempotency_key"] == detail["batch_key"].encode().hex()
            and plan["evidence"] == [dict(doc_commit=doc["doc_commit"], document_oid=doc["oid"], role=1)],
            "review did not unlock the exact workpaper")
    observed = dict(generated_intake=error["refusal_id"], unreviewed_feed=unreviewed["refusal_id"],
                    grade=doc["grade"], reviewed_sources=len(plan["evidence"]))
    require(observed == INTAKE_EXPECTED, "wrong provenance control")
    return observed


def retain_batch(book, i):
    retained, detail = batch_detail(book, i)
    doc, _ = m.upload(book, retained, "application/vnd.franken.subledger-detail.v1")
    require(doc["oid"] == detail["document_oid"], "different source")
    return dict(document="D:" + doc["oid"], date=m.DATE, key=detail["batch_key"])


def exercise_batch(book, done):
    members = [retain_batch(book, i) for i in (100, 200, 300)]
    path = save(book.directory / "batch.json", members[:2])
    changed = save(book.directory / "changed.json", members[1:])
    args = ["subledger", "feed", "--key", "post-two", "--input"]
    book.one(*args, path, "--dry-run", event="batch_plan")
    posted = book.one(*args, path, event="batch_posted")
    require(posted["already_recorded"] is False and len(posted["members"]) == 2,
            "wrong atomic member count")
    for member, request in zip(posted["members"], members):
        verified = book.one("subledger", "verify-feed", member["vid"],
                            event="external_subledger_reconciled")
        require(verified["batch_key"] == request["key"] and verified["reconciled"] is True
                and verified["recorded_at"] == posted["recorded_at"], "partial or substituted member")
    done(13)
    second = book.one(*args, path, event="batch_posted")
    require(second["already_recorded"] is True and second["recorded_at"] == posted["recorded_at"]
            and [(v["vid"], v["entry_digest"]) for v in second["members"]] ==
                [(v["vid"], v["entry_digest"]) for v in posted["members"]], "reposted batch")
    done(2)
    error = book.one(*args, changed, expected_exit=6, event="error")
    require(error["exit"] == 6 and error["refusal_id"], "missing conflict refusal")
    m.certified(book, {"403": [300, 0], "108": [0, 300]})
    done(3)


def exercise_daemon(book, daemon, done):
    with daemon.writer(book):
        other = daemon.run(["serve", "--book", book.path, "--json"], book.directory)
        require(other.returncode == 6 and json.loads(other.stdout)["data"]["refusal_id"]
                == "FA-REF-018", "second writer did not return FA-REF-018")
        done(11)
        exercise_batch(book, done)


def closed_original(book):
    source = save(book.directory / "closed-source.json", dict(kind="late charge", cents=1))
    doc, _ = m.upload(book, source, "application/json")
    book.one("period", "close", m.PERIOD, "--reason", "Scheduled", "--yes")
    file = save(book.directory / "late.json", dict(
        effective_date=m.DATE, idempotency_key="late-charge",
        legs=[m.leg("debit", "403", 1), m.leg("credit", "108", 1)]))
    error = book.one("post", "--intent", file, "--evidence", doc["oid"],
                     expected_exit=7, event="error")
    require(error["refusal_id"] == "FA-REF-010", "expected closed period refusal")


def refusal_checks(comp, root, book_id):
    key = secrets.token_hex(32).encode()
    packet = m.compiler_call(comp, "month", book_id, "0", secret=key)
    doc = packet["outbox"][0]
    file = save(root / "valid.outbox", doc)
    doc["body"]["preparer"] += "X"
    changed = save(root / "altered.outbox", doc)
    for principal, source, secret in (("operator", changed, key),
                                      ("operator", file, secrets.token_hex(32).encode()),
                                      ("someone-else", file, key)):
        result = comp.run(["compile", book_id, "RC", principal, source], root, secret)
        require(result.returncode == 1 and not result.stdout, "accepted invalid outbox")
    for value in ("1.00 MMBtu", "1.00 CAD", "0.001 USD", "-0.01 USD"):
        try:
            m.cents(value)
        except Refusal:
            continue
        raise Refusal("physical or malformed money accepted")


def retained_input_checks(directory, requests):
    for request in requests:
        anchor = dict(signed_input=request["signed_input"], source=request["source"],
                      key=request["detail"]["batch_key"])
        verify_signed_input(directory, anchor)
        other = dict(anchor["signed_input"], index=(anchor["signed_input"]["index"] + 1) % len(requests))
        for change in (dict(signed_input=other), dict(key="different-key"), dict(source="0"*64)):
            try:
                verify_signed_input(directory, {**anchor, **change})
            except Refusal:
                continue
            raise Refusal("accepted another signed posting as recovery input")


def start_log(pins):
    pins["registry"] = tl.blake3_file(str(ROOT / "registries/gates.toml"))
    pins["stack_lock"] = tl.blake3_file(str(ROOT / "franken-stack.lock"))
    pins["fixtures"] = tl.blake3_file(str(SAT / "monthly.py"))
    # recovery.exercise implements both interrupted writer scenarios.
    pins["recovery"] = pins["mutation_library"] = tl.blake3_file(str(SAT / "recovery.py"))
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    return tl.TestlogWriter("BD-196", str(ROOT), __file__, "satellite", pins, label,
                            replay_argv=["bash", "tests/e2e/fa_conformance_harness.sh"])


def main():
    log_var = os.environ.get("FPLINE_TESTLOG_OUT")
    base = os.environ.get("BIG_SCRATCH") or (str(Path(log_var).resolve().parent) if log_var else None)
    work = Path(tempfile.mkdtemp(prefix="fpl-fa-", dir=base))
    log_path = log_var or str(work / "bd196.ndjson")
    tools = {name: binary(name) for name in ("fa", "fad", "fa-verify")}
    revision = os.environ.get("FPLINE_FA_REV", "")
    compiler = Path(os.environ.get("FPLINE_FA_COMPILER") or "/nonexistent")
    expected = {k: t[2] for k, t in tools.items()}
    observed = {k: t[1] for k, t in tools.items()}
    pins = {"basis": tl.blake3_file(str(SAT / "basis.py")),
            "closing": tl.blake3_file(str(SAT / "closing.py")),
            "transport": tl.blake3_file(str(SAT / "transport.py")),
            "revision": tl.blake3_file(str(SAT / "revision.py")),
            "settlement": tl.blake3_file(str(SAT / "settlement.py")),
            "downstream": tl.blake3_file(str(SAT / "downstream.py")),
            "page700": tl.blake3_file(str(SAT / "page700.py")),
            "filing_fixture": tl.blake3_file(str(page700.SOURCE)),
            "ferc_concepts": tl.blake3_file(str(page700.MAP)),
            "service": tl.blake3_file(str(ROOT / "crates/fpline-service/fa_process.py")),
            "satellite_lock": tl.blake3_file(str(SAT / "Cargo.lock")),
            "fa_expected": tl.blake3_bytes(encode([revision, expected])),
            "fa_observed": tl.blake3_bytes(encode(observed))}
    for part in ("201", "352"):
        pins["chart_" + part] = tl.blake3_file(str(ROOT / f"registries/charts/ferc_part_{part}.toml"))
    for name, digest in observed.items():
        if digest:
            pins["bin:" + name] = "blake3:" + digest
    if compiler.is_file():
        pins["bin:compiler"] = tl.blake3_file(str(compiler))
    log = start_log(pins)
    cases = []
    states = {}
    last = time.monotonic_ns()

    def emit(step, state, reason=None, measurement=None, *, reason_count=None, case=None, comparison=None):
        nonlocal last
        t = time.monotonic_ns()
        value = {"t": "bool", "v": state == "PASS"}
        target = {"t": "bool", "v": True, "src": "spec:BD-196"}
        if reason_count is not None:
            target = {"t": "int", "v": "5", "src": "spec:BD-196"}
            value = tl.capture_typed_value(reason_count)
        if comparison is not None:
            expected_map, actual_map = comparison
            target = dict(tl.capture_typed_value(expected_map), src="spec:BD-196")
            value = tl.capture_typed_value(actual_map)
        if state == "NOT-RUN":
            value = {"t": "not_run", "reason": reason}
        if measurement:
            count, p99 = measurement
            value = tl.capture_typed_value(dict(posts=count, p99_ns=p99))
        fields = recovery_fields(pins, case) if case else dict(
            inputs=pins, seed=None, fault=None, decision="none")
        # FA-ACC rows are steps of INT-FA-PL-001, not gate IDs (V-07).
        log.emit(step=step.lower().replace("-", "_"),
                 gate=step if step.startswith(("KILL-", "GATE-")) else GATE,
                 expected=None if measurement else target,
                 observed=value, cmp_op="none" if measurement else "eq", verdict=state,
                 reason=reason, refusal=None, exec_rec=None, elapsed_ms=(t-last)/1e6, **fields)
        last = t
        states[step] = dict(verdict=state, reason=reason)

    def done(i):
        emit(ROWS[i-1], "PASS")

    reason = probe(observed, expected)
    if not reason and not re.fullmatch(r"[0-9a-f]{40}", revision):
        reason = "missing_source_revision"
    if not reason and "bin:compiler" not in pins:
        reason = "compiler_unreachable"
    emit("probe", "NOT-RUN" if reason else "PASS", reason)
    replay_reason = replay_blocker(observed, expected)
    failed = False
    if not reason or not replay_reason:
        contract_step = ROWS[0] if not reason else "reference.contract"
        try:
            fa = Executable(work, tools["fa"][0], "fa", expected["fa"], tl.blake3_file)
            measured = contract_coverage(work, fa, pins)
            emit(contract_step, "PASS", comparison=(CONTRACT_EXPECTED, measured))
        except ERRORS as exc:
            emit(contract_step, "FAIL", (str(exc) or type(exc).__name__)[:160])
            failed = True
    if failed:
        emit("reference.replay", "NOT-RUN", "prerequisite_failed")
    elif replay_reason:
        emit("reference.replay", "NOT-RUN", replay_reason)
    else:
        try:
            measured = replay_clients(work, tools, pins)
            emit("reference.replay", "PASS", comparison=(REPLAY_EXPECTED, measured))
        except ERRORS as exc:
            emit("reference.replay", "FAIL", (str(exc) or type(exc).__name__)[:160])
    # A replay failure must fail the invocation, but never suppress independent
    # signed checks or stand in for any row of the admission matrix.
    comp = None
    if "bin:compiler" in pins:
        phase = "outbox.preflight"
        try:
            comp = Executable(work, compiler, "compiler", pins["bin:compiler"][7:], tl.blake3_file)
            # This comparison is useful even on a worker with no native FA binaries.
            # It makes no accounting admission claim.
            book_id = "83c2ec14dcbb7a23bf9bc34093cd1b51"
            refusal_checks(comp, work, book_id)
            for part in ("201", "352"):
                m.chart(part, comp)
            for sample in range(50):
                directory = work / f"preflight-{sample:02}"
                directory.mkdir(mode=0o700)
                requests, _ = m.scenario(directory, book_id, comp, sample)
                retained_input_checks(directory, requests)
            # Check signed, repeated source lines even on a compiler-only worker.
            directory = work / "preflight-detail"
            directory.mkdir(mode=0o700)
            requests, totals = m.scenario(directory, book_id, comp, 0, receipts=[3_906_250] * 32)
            retained_input_checks(directory, requests)
            revenue, = [r for r in requests if ":fa.rev:" in r["detail"]["batch_key"]]
            rows = revenue["detail"]["rows"]
            require(len({r["source_digest"] for r in rows}) == len(rows) == 64
                    and m.gross_legs(rows) == m.assumptions(0)["rev"]
                    and totals == m.accumulate([r for flow in m.assumptions(0).values() for r in flow]),
                    "repeated receipts changed the signed March trial balance")
            pins["detailed_outbox"] = tl.blake3_file(str(directory / "packet.json"))
            directory = work / "preflight-source"
            directory.mkdir(mode=0o700)
            requests, combined = m.scenario(directory, book_id, comp, 0, ledger=transport_lines())
            retained_input_checks(directory, requests)
            sourced, = [r for r in requests if "transport" in r]
            require(combined == totals and len(sourced["detail"]["rows"]) == 2
                    and sourced["transport"]["count"] == 1003, "signed source changed gross accounts")
            pins["transport_outbox"] = tl.blake3_file(str(directory / "packet.json"))
            emit("outbox.preflight", "PASS")
            phase = "recovery.preflight"
            runs = [recovery.schedule(comp, int(seed)) for seed in RECOVERY_FAULTS]
            require(runs[0]["trace"] != runs[1]["trace"], "identical recovery traces")
            pins["recovery_schedules"] = tl.blake3_bytes(encode(runs))
            emit("recovery.preflight", "PASS")
            phase = "page700.preflight"
            for year in range(2021, 2026):
                directory = work / f"preflight-{year}"
                directory.mkdir(mode=0o700)
                _, requests, *_ = page700.preflight(directory, book_id, comp, year)
                retained_input_checks(directory, requests)
            emit("page700.preflight", "PASS")
        except ERRORS as exc:
            emit(phase, "FAIL", (str(exc) or type(exc).__name__)[:120])
            if phase == "outbox.preflight":
                emit("recovery.preflight", "NOT-RUN", "prerequisite_failed")
            if phase != "page700.preflight":
                emit("page700.preflight", "NOT-RUN", "prerequisite_failed")
            failed = True
    else:
        emit("outbox.preflight", "NOT-RUN", "compiler_unreachable")
        emit("recovery.preflight", "NOT-RUN", "compiler_unreachable")
        emit("page700.preflight", "NOT-RUN", "compiler_unreachable")
    if not reason and not failed:
        phase = "snapshot"
        try:
            binaries = {name: Executable(work, p, name, pin, tl.blake3_file)
                        for name, (p, _, pin) in tools.items() if name != "fa"}
            phase = "charts"
            try:
                book = m.prepare(fa, work / "batch", m.chart("201", comp))
            except ChartRefused as exc:
                emit("KILL-FA-FIT", "FAIL", fit_trigger(False))
                emit(ROWS[13], "FAIL", str(exc))
                raise
            emit("KILL-FA-FIT", "PASS")
            m.prepare(fa, work / "chart352", m.chart("352", comp), period=False)
            done(14)
            phase = "recovery"
            dest = work / "recovery"
            dest.mkdir(mode=0o700)
            recovered = m.run_months(dest, fa, comp, 1, binaries["fa-verify"],
                                     recovery=True, daemon=binaries["fad"], receipts=[3_906_250] * 32)
            save(dest / "result.json", recovered)
            pins["recovery_outbox"] = tl.blake3_file(str(dest / "episode-00/regulatory/packet.json"))
            pins["recovery_result"] = tl.blake3_bytes(encode(recovered))
            reconciled = recovery_coverage(dest, recovered, fa, binaries["fad"])
            check_schedules(runs, reconciled)
            cases = reconciled
            for case in cases:
                emit("recovery." + case["seed"], "PASS", case=case)
            done(19)
            phase = "detail"
            detail = detail_coverage(book, dest / "episode-00/regulatory", recovered)
            pins["detail_limits"] = tl.blake3_bytes(encode(detail))
            emit(ROWS[3], "PASS", comparison=(DETAIL_EXPECTED, detail))
            phase = "evidence"
            intake = evidence_coverage(book)
            pins["intake"] = tl.blake3_bytes(encode(intake))
            emit("evidence.intake", "PASS", comparison=(INTAKE_EXPECTED, intake))
            emit(ROWS[4], "NOT-RUN", "generated_grade_refused_at_intake_FA_REF_084")
            # Keep the two sensitivity layers outside the 50 unchanged,
            # four-entry differential episodes and their scale denominators.
            phase = "basis"
            basis_root = work / "basis"
            basis_root.mkdir(mode=0o700)
            comparison = m.run_months(basis_root, fa, comp, 1, binaries["fa-verify"],
                                      basis_inputs=basis.DEFAULTS)
            pins["basis_result"] = tl.blake3_bytes(encode(comparison))
            save(basis_root / "result.json", comparison)
            reject_basis_changes(basis_root / "episode-00", comparison["first"]["basis"])
            emit(ROWS[14], "PASS", reason_count=reason_coverage(comparison))
            phase = "page700"
            reports = [page700.run_year(work, fa, comp, binaries["fa-verify"], year, late_cost=1)
                       for year in range(2021, 2026)]
            require(all(r["mode"] == "stamp-outbox" for r in reports)
                    and len({r["workpaper_blake3"] for r in reports}) == 5, "incomplete Page 700 years")
            pins["issued_workpapers"] = tl.blake3_bytes(encode(reports))
            done(16)
            phase = "writer"
            exercise_daemon(book, binaries["fad"], done)
            closed_original(book)
            emit("period.closed_original", "PASS")
            phase = "closing"
            close_root = work / "closing"
            close_root.mkdir(mode=0o700)
            closed = m.run_months(close_root, fa, comp, 1, binaries["fa-verify"],
                                  basis_inputs=basis.DEFAULTS, late_depreciation=123,
                                  receipts=[2_900_000]*42 + [3_200_000])
            save(close_root / "result.json", closed)
            directory = close_root / "episode-00/regulatory"
            pins["closing_result"] = tl.blake3_bytes(encode(closed))
            pins["adjusting_outbox"] = tl.blake3_file(str(directory / "adjustment.outbox"))
            emit(ROWS[5], "PASS", comparison=(CLOSE_EXPECTED, close_coverage(directory, closed)))
            phase = "transport"
            source_root = work / "transport"
            source_root.mkdir(mode=0o700)
            sourced_month = m.run_months(source_root, fa, comp, 1, binaries["fa-verify"],
                                         basis_inputs=basis.DEFAULTS, late_depreciation=123,
                                         ledger=transport_lines(), recovery=True)
            save(source_root / "result.json", sourced_month)
            directory = source_root / "episode-00/regulatory"
            pins["transport_result"] = tl.blake3_bytes(encode(sourced_month))
            close_coverage(directory, sourced_month)
            measured = transport_coverage(directory, sourced_month, fa, closed)
            pins["receipt_proof"] = tl.blake3_file(str(directory / "transport-proof.json"))
            emit("transport.receipt", "PASS", comparison=(TRANSPORT_EXPECTED, measured))
            for variant, expected_revision in REVISION_EXPECTED.items():
                phase = "transport.revision." + variant
                revision_root = work / phase
                revision_root.mkdir(mode=0o700)
                revised = m.run_months(revision_root, fa, comp, 1, binaries["fa-verify"],
                                       basis_inputs=basis.DEFAULTS, recovery=True, ledger=transport_lines(),
                                       revised_ledger=revised_lines(variant),
                                       late_depreciation=123 if variant == "refund" else None)
                save(revision_root / "result.json", revised)
                pins["revision_" + variant] = tl.blake3_bytes(encode(revised))
                pins["proof_" + variant] = tl.blake3_file(str(revision_root / "episode-00/revision-proof.json"))
                pins["month_" + variant] = "blake3:" + revised["month_blake3"]
                measured, layers = revision_coverage(revision_root, revised, fa, variant, binaries["fa-verify"])
                emit(phase, "PASS", comparison=(expected_revision, measured))
                emit(phase + ".books", "PASS", comparison=(CROSS_BOOK_EXPECTED, layers))
            phase = "monthly"
            result = m.run_months(work, fa, comp, 50, binaries["fa-verify"], check_tamper=True)
            require(result["differential_episodes"] == 50 and result["entries"] == 200,
                    "incomplete differential")
            save(work / "result.json", result)
            pins["outboxes"] = tl.blake3_bytes(encode([
                tl.blake3_file(str(work / f"episode-{i:02}/regulatory/packet.json")) for i in range(50)]))
            done(7)
            done(8)
            done(17)
            if os.environ.get("FPLINE_FA_SCALE_RELEASE_BLAKE3") == fa.pin:
                phase = "scale"
                scale_run(m.prepare(fa, work / "scale", m.chart("201", comp)), binaries["fad"], emit)
        except ERRORS as exc:
            emit({"basis": ROWS[14], "recovery": ROWS[18], "closing": ROWS[5],
                  "detail": ROWS[3]}.get(phase, "failure." + phase),
                 "FAIL", (str(exc) or type(exc).__name__)[:120])
            failed = True
    missing = {5: "generated_trunk_control_required",
               9: "release_100000_required", 10: "physical_units_deferred_F1",
               12: "lab_runtime_1000_seeds_required",
               18: "release_1000_10000_100000_required"}
    for i, row in enumerate(ROWS, 1):
        if row not in states:
            emit(row, "NOT-RUN", reason or missing.get(i, "prerequisite_failed"))
    state = "FAIL" if failed or states["reference.replay"]["verdict"] == "FAIL" else admission(states)
    for name in (GATE, "GATE-FA-01"):
        emit(name, state, None if state == "PASS" else
             ("row_failure" if state == "FAIL" else reason or "incomplete_matrix"))
    if "KILL-FA-FIT" not in states:
        emit("KILL-FA-FIT", "NOT-RUN", reason or "no_eligible_chart_result")
    if "KILL-FA-SCALE" not in states:
        emit("KILL-FA-SCALE", "NOT-RUN", reason or "no_eligible_release_sample")
    report = log.finish_and_write(log_path)
    raw = Path(log_path).read_bytes()
    require(tl.blake3_bytes(raw) == report["log_digest"], "changed FA test log")
    check_recovery_log([json.loads(line, object_pairs_hook=unique) for line in raw.splitlines()], cases)
    save(work / "admission.json", dict(fa_revision=revision, expected=expected, observed=observed,
         log_digest=report["log_digest"], rows=states, admitted=state == "PASS",
         skipped=[k for k, v in states.items() if v["verdict"] == "NOT-RUN"]))
    print(json.dumps({k: str(v) for k, v in report.items()} | {"work": str(work)}))
    required = os.environ.get("FPLINE_FA_REQUIRE_REPLAY") == "1"
    return int(report["verdict"] == "FAIL" or (required and states["reference.replay"]["verdict"] != "PASS"))


if __name__ == "__main__":
    sys.exit(main())
