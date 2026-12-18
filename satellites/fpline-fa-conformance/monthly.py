"""Post a synthetic pipeline month into isolated FA books. Never accepts an existing book."""
import argparse
from collections import Counter
from contextlib import nullcontext
from fractions import Fraction
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import struct
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/e2e"))
sys.path.insert(0, str(ROOT / "crates/fpline-service"))
import testlog_v1 as tl
import transport
from fa_process import Executable, FeedSlot, Indeterminate, SandboxBook, encode, persist, require, save, unique

DATE = "2026-03-31"
PERIOD = "FY2026-P03"
ENTITY = "ENT-RC1"
REVIEWER = "synthetic-reviewer"
REASONS = ("ASC980-NotApplied", "AFUDC-EquityVsCapInt", "CostOfRemovalReclass",
           "AcqAdjVsPushdown", "LeaseClassification")


def vertex(domain, *fields):
    raw = domain + b"".join(struct.pack("<I", len(v)) + v for v in fields)
    return bytes.fromhex(tl.blake3_hex(raw)[:32])


def principal(name):
    return vertex(b"fa:vid:principal:v1", name.encode())


def entry(book, key):
    return vertex(b"fa:vid:entry:v1", bytes.fromhex(book),
                  principal("operator"), key.encode())[::-1].hex()


def usd(minor):
    require(isinstance(minor, int) and minor >= 0, "unsigned cents required")
    return f"{minor // 100}.{minor % 100:02d} USD"


def cents(amount):
    require(re.fullmatch(r"(0|[1-9][0-9]*)\.[0-9]{2} USD", amount), "unexpected unit or scale")
    return int(amount[:-4].replace(".", ""))


def leg(side, code, amount, project=False):
    return dict(side=side, account=code, amount=usd(amount), entity=ENTITY,
                dimensions={"project": "P1"} if project else {})


def assumptions(i):
    # Separate exact calculation, with ties to even on each accrual.
    excess = 8_000_000_000 + i * 100_000
    debt = round(Fraction(2_000_000_000 * 50 + excess * 33, 12_000))
    equity = round(Fraction(excess * 48, 12_000))
    dep = round(Fraction((1_000_000_000 + i * 100_000) * 3, 1200))
    def pair(dr, cr, value):
        return [leg("debit", dr, value), leg("credit", cr, value)]
    return {"rev": pair("131", "489.2", 125_000_000 + i * 123),
            "om": pair("853", "131", 37_500_000 + i * 47),
            "dep": pair("403", "108", dep),
            "af": [leg("debit", "107", debt + equity, True),
                   leg("credit", "432", debt, True), leg("credit", "419.1", equity, True)]}


def compiler_call(compiler, *args, secret=b""):
    proc = compiler.run(args, compiler.home, secret)
    require(proc.returncode == 0, f"compiler exited {proc.returncode}: {proc.stderr[:300]!r}")
    return json.loads(proc.stdout, object_pairs_hook=unique)


def chart(part, compiler):
    types = {"asset": "Asset", "contra_asset": "Asset", "revenue": "Revenue",
             "expense": "Expense", "other_income": "Revenue", "interest_credit": "Revenue",
             "liability": "Liability", "equity": "Equity"}
    path = ROOT / f"registries/charts/ferc_part_{part}.toml"
    rows = tomllib.loads(path.read_text(encoding="utf8"))["account"]
    expected = [dict(code=r["code"], unit="USD", name=r["name"], type=types[r["statement"]],
                     normal_balance=r["normal_balance"]) for r in rows if r["leaf"]]
    if compiler:
        actual = compiler_call(compiler, "chart", part)["accounts"]
        require(Counter(map(encode, expected)) == Counter(map(encode, actual)), "chart mismatch")
        return actual
    return expected


def prepare(binary, directory, accounts, *, period=True):
    book = SandboxBook(binary, directory)
    for offset in range(0, len(accounts), 16):
        rows = accounts[offset:offset+16]
        file = save(directory / f"chart-{offset}.json", {"accounts": rows})
        installed = book.one("chart", "import", file, event="chart_installed")
        require(installed["accounts"] == len(rows), "partially installed chart")
    if period:
        book.one("dimension", "add", "project", "P1", "--name", "Construction",
                 event="dimension_value_recorded")
        book.one("period", "create", "--fiscal-year", "2026", event="periods_created")
        opened = book.one("period", "open", PERIOD, event="period_transitioned")
        require(opened["period"] == PERIOD and opened["to"] == "Open", "unexpected period")
    return book


def accumulate(rows):
    balances = {}
    for r in rows:
        require(r["side"] in ("debit", "credit") and r["entity"] == ENTITY, "unexpected leg")
        code = r["account"]
        totals = balances.setdefault(code, [0, 0])
        totals[int(r["side"] == "credit")] += cents(r["amount"])
    return balances


def receipt_rows(values):
    require(type(values) is list and 1 <= len(values) <= 64
            and all(type(n) is int and 0 < n <= 10**12 for n in values),
            "provide 1..64 positive transportation receipts of at most 1000000000000 cents each")
    return [leg(side, account, amount) for amount in values
            for side, account in (("debit", "131"), ("credit", "489.2"))]


def from_signed_month(directory, book_id, compiler, paths):
    """Accept a retained *simulation* with different amounts. Require all four flows."""
    require(len(paths) == 4 and compiler is not None, "four signed files and compiler required")
    secret = sys.stdin.buffer.read(4097)
    require(0 < len(secret) <= 4096, "supply outbox secret on stdin")
    files = []
    for n, path in enumerate(paths):
        with path.open("rb") as stream:
            raw = stream.read(1_048_577)
        require(len(raw) <= 1_048_576, "oversize outbox")
        files.append(persist(directory / f"input-{n}.outbox", raw))
    packet = compiler_call(compiler, "compile", book_id, "RC", "operator", *files, secret=secret)
    inputs = {}
    shapes = assumptions(0)
    slots = set()
    for doc in packet["outbox"]:
        body = doc["body"]
        key = body["idempotency_key"]
        match = re.fullmatch(r"fpline1:sim\.[a-z0-9]+\.[0-9a-f]{8}:fa\.(rev|om|dep|af):"
                             r"RC:ENT-RC1\.A:PM2026-03:g0", key)
        require(match and match[1] not in slots, "expected distinct March simulation slots")
        slot = match[1]
        slots.add(slot)
        rows = body["entry"]["lines"]
        if slot == "rev":
            shapes[slot] = receipt_rows([cents(row["amount"]) for row in rows[::2]])
        require(len(rows) == len(shapes[slot]), "unexpected leg count")
        inputs[key] = []
        for row, shape in zip(rows, shapes[slot]):
            actual = {k: row[k] for k in shape}
            require(actual == dict(shape, amount=row["amount"]) and cents(row["amount"]) > 0,
                    "unknown account, unit, entity, side or dimension")
            require(slot != "rev" or actual == shape, "transportation receipt pair does not balance")
            inputs[key].append(actual)
    require(slots == shapes.keys(), "missing signed flow")
    return packet, inputs, secret


def scenario(directory, book_id, compiler, i, paths=None, receipts=None, ledger=None):
    packet = secret = None
    flows = assumptions(i)
    bound = None
    if ledger is not None:
        require(i == 0 and not paths and receipts is None, "conflicting transportation sources")
        file, bound = transport.retain(directory, ledger)
        flows["rev"] = [leg("debit", "131", bound["cents"]), leg("credit", "489.2", bound["cents"])]
    if receipts is not None:
        require(not paths, "retained outboxes already specify all receipts")
        flows["rev"] = receipt_rows(receipts)
    inputs = {f"fpline1:sim.w7kq2ma.{i:08x}:fa.{name}:RC:{ENTITY}.A:PM2026-03:g0": rows
              for name, rows in flows.items()}
    if paths:
        packet, inputs, secret = from_signed_month(directory, book_id, compiler, paths)
    elif compiler:
        secret = secrets.token_hex(32).encode()
        if bound:
            packet = compiler_call(compiler, "month-transport", book_id, file, secret=secret)
        else:
            amounts = [",".join(map(str, receipts))] if receipts is not None else []
            packet = compiler_call(compiler, "month", book_id, str(i), *amounts, secret=secret)
    return preflight(directory, book_id, compiler, inputs, packet, secret, DATE, transport_source=bound)


def feed_rows(rows, source, *, signed_input):
    def digest(n, row):
        if signed_input:
            return tl.blake3_hex(b"fpline.fa.source-line.v1\0" + source.encode() + struct.pack("<Q", n))
        return tl.blake3_hex(encode([source, n, row]))
    return [dict(row, source_digest=digest(n, row)) for n, row in enumerate(rows)]


def check_dispatch_keys(keys):
    """The signed slot must fit both wire fields unchanged, even in reference mode."""
    for member, key in enumerate(keys, 1):
        raw = key.encode("utf-8")
        failed = [f"{field} limit={limit}" for field, limit in
                  (("PostEntry.idempotency_key", 64), ("feed.batch_key", 128))
                  if not 1 <= len(raw) <= limit]
        if failed:
            raise ValueError(f"FA preflight bytes={len(raw)} member={member} "
                             f"{', '.join(failed)} key_digest={tl.blake3_bytes(raw)}")


def preflight(directory, book_id, compiler, inputs, packet, secret, date, *,
              command="compile", source_binding=None, transport_source=None):
    check_dispatch_keys(inputs)
    expected = accumulate([r for rows in inputs.values() for r in rows])
    if compiler is None:
        # A separately labelled FA-only run. No simulated shadow fold or Rust receipt.
        requests = []
        for key, rows in inputs.items():
            basis = [key, rows] if source_binding is None else [key, rows, source_binding]
            sourced = transport_source if key == transport.KEY else None
            if sourced:
                basis.append(sourced)
            source = tl.blake3_hex(encode(basis))
            detail = dict(feed="fpline", batch_key=key, effective_date=date,
                          rows=transport.detail(rows, sourced) if sourced else
                          feed_rows(rows, source, signed_input=False))
            requests.append(dict(detail=detail, entry=entry(book_id, key), source=source,
                                 dispatch=tl.blake3_hex(encode([book_id, detail]))))
            if sourced:
                requests[-1]["transport"] = sourced
        save(directory / "reference-inputs.json", requests)
        return requests, expected
    save(directory / "packet.json", packet)
    require(packet["basis_state"] == "ShadowUncertified", "incorrect basis")
    # Take the real serialized outbox path, including signature verification and parsing.
    files = [save(directory / f"{j}.outbox", doc) for j, doc in enumerate(packet["outbox"])]
    if transport_source:
        command = "compile-transport"
        files.insert(0, directory / ("transport-" + transport_source["source_sha256"] + ".json"))
    reloaded = compiler_call(compiler, command, book_id, "RC", "operator", *files,
                             secret=secret)
    require(reloaded == packet, "retained outbox does not reproduce packet")
    want = [dict(key=k, entity=ENTITY, account=r["account"], side=r["side"], currency="USD",
                 minor=str(cents(r["amount"])), dimensions=r["dimensions"])
            for k, rows in inputs.items() for r in rows]
    require(Counter(map(encode, want)) == Counter(map(encode, packet["register"])), "register mismatch")
    trial = [dict(entity=ENTITY, code=k, currency="USD", debits=str(v[0]), credits=str(v[1]))
             for k, v in expected.items()]
    require(Counter(map(encode, trial)) == Counter(map(encode, packet["shadow"])), "fold mismatch")
    requests = reloaded["requests"]
    sources = {doc["body"]["idempotency_key"]: (i, doc) for i, doc in enumerate(packet["outbox"])}
    require(len(sources) == len(packet["outbox"]) and sources.keys() == inputs.keys(), "wrong signed source set")
    require(Counter(r["detail"]["batch_key"] for r in requests) == Counter(inputs.keys()),
            "different entry set")
    for r in requests:
        detail = r["detail"]
        key = detail["batch_key"]
        index, doc = sources[key]
        require(doc["body_digest"] == r["source"] and r["intent"]["legs"] == inputs[key]
                and r["intent"]["idempotency_key"] == key
                and r["intent"]["effective_date"] == date, "intent changed")
        if transport_source and key == transport.KEY:
            require(doc["body"]["evidence_refs"] == [f"fpline.synthetic.transport.v1/{transport_source['count']}"]
                    and doc["body"]["workpaper"]["workpaper_digest"] == "blake3:" + transport_source["root"],
                    "signed transportation commitment differs from source")
            want = transport.detail(inputs[key], transport_source)
            r["transport"] = transport_source
        else:
            want = feed_rows(inputs[key], r["source"], signed_input=True)
        require(detail == dict(feed="fpline", effective_date=date, batch_key=key, rows=want)
                and entry(book_id, key) == r["entry"], "foreign workpaper or destination")
        dispatch = dict(vid=r["entry"], key=key, source=r["source"], detail=detail, intent=r["intent"])
        require(tl.blake3_hex(encode(dispatch)) == r["dispatch"], "different dispatch commitment")
        # Bind the exact signed bytes just verified by the compiler. Request order
        # need not be storage order. Never retain the ephemeral signing secret.
        r["signed_input"] = dict(index=index, sha256=hashlib.sha256(encode(doc)).hexdigest())
    return requests, expected


def native_legs(book, rows):
    return native_legs_for_id(book.id, rows)


def native_legs_for_id(book_id, rows):
    bid = bytes.fromhex(book_id)
    def dim(n, name, value):
        vid = vertex(b"fa:vid:dimension-value:v1", bid, name.encode(), value.encode())
        return dict(dimension=n, value=vid[::-1].hex())
    legs = []
    for r in rows:
        dims = [dim(1, "legal_entity", r["entity"])]
        if r["dimensions"]:
            require(r["dimensions"] == {"project": "P1"}, "unexpected dimension")
            dims.append(dim(4, "project", "P1"))
        account = vertex(b"fa:vid:account:v1", bid, r["account"].encode())[::-1].hex()
        legs.append(dict(side=r["side"], amount=r["amount"], account=account, dimension_set=dims))
    return legs


def retain_workpaper(book, file, mime):
    doc = book.one("document", "add", file, "--kind", "Workpaper", "--grade", "AgentUpload",
                   "--mime", mime, event="document")
    require(doc["grade"] == "AgentUpload" and doc["kind"] == "Workpaper"
            and doc["self_sourced"] is True and doc["size"] == file.stat().st_size,
            "unexpected grade, provenance or length")
    return doc


def review_workpaper(book, doc):
    # A second embedded simulation identity, never independent review.
    review = book.one("attest", "review", doc["oid"], "--as", REVIEWER,
                      principal=REVIEWER, event="attestation_recorded")
    require(review["subject"] == doc["oid"] and review["claim"] == "Reviewed", "review mismatch")
    return review


def upload(book, file, mime):
    doc = retain_workpaper(book, file, mime)
    return doc, review_workpaper(book, doc)["attestation_vid"]


def gross_legs(rows):
    """FA folds by account, unit, dimensions and side. Never net opposite sides."""
    groups = {}
    for row in rows:
        n = cents(row["amount"])
        require(n > 0 and row["entity"] == ENTITY and row["side"] in ("debit", "credit"),
                "unexpected external detail")
        key = (row["account"], row["side"], row["entity"], tuple(sorted(row["dimensions"].items())))
        groups[key] = groups.get(key, 0) + n
    require(2 <= len(groups) <= 32, "external summary requires 2..32 gross legs")
    return [dict(account=k[0], side=k[1], entity=k[2], dimensions=dict(k[3]), amount=usd(v))
            for k, v in groups.items()]


def check_summary(expected, observed):
    require(Counter(map(encode, observed)) == Counter(map(encode, expected)),
            "FPLINE-REF-513: source detail does not fold to the gross posting legs")


def stage_feed(book, request, *, date=DATE):
    detail = request["detail"]
    key = detail["batch_key"]
    require(detail["effective_date"] == date, "outbox date differs from booked date")
    vid = request["entry"]
    check_dispatch_keys([key])
    require(entry(book.id, key) == vid, "invalid entry identity")
    path = book.directory / vid
    rows = detail["rows"]
    require(2 <= len(rows) <= 128 and len({r["source_digest"] for r in rows}) == len(rows),
            "out-of-range or duplicate source rows")
    legs = native_legs(book, gross_legs(rows))
    file = save(path.with_suffix(".json"), detail)
    workpaper = path.with_suffix(".bin")
    d = book.one("subledger", "detail", "--input", file, "--out", workpaper,
                 event="external_subledger_detail")
    require(d["batch_key"] == key and d["detail_rows"] == len(rows) and d["summary_legs"] == len(legs)
            and d["feed"] == detail["feed"] == "fpline" and d["effective_date"] == date
            and d["encoded_bytes"] == workpaper.stat().st_size <= d["max_encoded_bytes"] == 8192
            and bytes.fromhex(d["bytes"]) == workpaper.read_bytes(), "changed workpaper")
    if "transport" in request:
        raw, commit, oid = transport.native(book.id, request["transport"])
        require(bytes.fromhex(d["bytes"]) == raw and d["doc_commit"] == commit
                and d["document_oid"] == oid, "transportation source does not reproduce the FA workpaper")
    return dict(legs=legs, native=d, detail_sha256=hashlib.sha256(encode(detail)).hexdigest())


def post(book, request, *, date=DATE, period=PERIOD, schedule=None, daemon=None, staged=None):
    staged = staged if staged is not None else stage_feed(book, request, date=date)
    detail = request["detail"]
    vid, key = request["entry"], detail["batch_key"]
    check_dispatch_keys([key])
    path = book.directory / vid
    workpaper = path.with_suffix(".bin")
    legs, d = staged["legs"], staged["native"]
    require(d["batch_key"] == key and d["effective_date"] == date and entry(book.id, key) == vid
            and staged["detail_sha256"] == hashlib.sha256(encode(detail)).hexdigest()
            and path.with_suffix(".json").read_bytes() == encode(detail)
            and workpaper.read_bytes() == bytes.fromhex(d["bytes"]), "staged feed changed")
    check_summary(native_legs(book, gross_legs(detail["rows"])), legs)
    doc, review = upload(book, workpaper, "application/vnd.franken.subledger-detail.v1")
    require(doc["oid"] == d["document_oid"] and doc["doc_commit"] == d["doc_commit"],
            "evidence substitution")
    path = path.with_suffix(".plan")
    plan = book.one("subledger", "feed", "--document", "D:" + doc["oid"], "--date", date,
                    "--key", key, "--dry-run", "--plan-out", path, event="plan")
    evidence = [dict(doc_commit=doc["doc_commit"], document_oid=doc["oid"], role=1)]
    require(plan["principal"] == principal("operator")[::-1].hex()
            and plan["idempotency_key"] == key.encode().hex()
            and plan["effective_date"] == date and plan["period"] == period
            and plan["evidence"] == evidence, "wrong plan scope or evidence")
    observed = [dict(account=r["account_vid"], side=r["side"], amount=r["amount"],
                     dimension_set=r["dimensions"]) for r in plan["legs"]]
    check_summary(legs, observed)
    raw = path.read_bytes()
    require(raw and raw == bytes.fromhex(plan["bytes"]), "retained plan differs from dry run")
    expectation = dict(
        book=book.id, pin=book.binary.pin, entry=vid, principal="operator", key=key,
        external_feed=True, directory=str(book.directory.resolve()), date=date, legs=legs,
        detail_rows=d["detail_rows"], detail_sha256=staged["detail_sha256"],
        reviewer=principal(REVIEWER)[::-1].hex(), snapshot_seq=plan["snapshot_seq"],
        plan_sha256=hashlib.sha256(raw).hexdigest(),
        source=request["source"], dispatch=request["dispatch"], period=period,
        evidence=evidence, review=review, intent_digest=plan["intent_digest"],
        proposal_digest=plan["proposal_digest"], plan_digest=plan["plan_digest"],
        certificate_digest=plan["certificate_digest"])
    if daemon:
        expectation["fad_pin"] = daemon.pin
    if "signed_input" in request:
        expectation["signed_input"] = request["signed_input"]
    if "transport" in request:
        expectation["transport"] = request["transport"]
        expectation["native_sha256"] = hashlib.sha256(bytes.fromhex(d["bytes"])).hexdigest()
    slot = FeedSlot(book.binary, book.directory, expectation, daemon=daemon)
    pin = tl.blake3_hex(encode(expectation))
    # Export the trusted lookup anchor before the only send, including when
    # an ordinary monthly or Page 700 run disappears without raising an error.
    print(f"Recovery input {slot.pending} BLAKE3 {pin}", file=sys.stderr, flush=True)
    try:
        if schedule is None:
            slot.publish()
        else:
            from recovery import exercise
            exercise(slot, schedule)
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
        raise Indeterminate(f"{slot.pending} BLAKE3 {pin}, do not resubmit ({exc})") from exc
    return vid


def certified(book, expected, *, period=PERIOD, name="march"):
    path = book.directory / f"{name}.cert"
    trial, cert = book.call("tb", "--period", period, "--certificate-out", path)
    original = (book.directory / f"{book.ordinal:04}.ndjson").read_bytes().splitlines(keepends=True)[0]
    require(trial["event"] == "trial_balance" and cert["event"] == "report_certificate",
            "wrong report type")
    replay = book.one("replay", path, event="trial_balance")
    require(original == (book.directory / f"{book.ordinal:04}.ndjson").read_bytes(),
            "trial-balance replay changed bytes")
    require(encode(trial["data"]) == encode(replay) and replay["balanced"] is True
            and replay["known_at"] == cert["data"]["known_at"], "certificate mismatch")
    balances = trial_cents(replay)
    require(expected == balances, "native debit/credit totals differ from input")
    return dict(oid=cert["data"]["oid"], output_digest=cert["data"]["output_digest"],
                replay_sha256=hashlib.sha256(original).hexdigest(),
                known_at=replay["known_at"], trial=balances)


def trial_cents(replay):
    balances = {}
    for row in replay["rows"]:
        code = row["code"]
        require(code not in balances and not cents(row["credits_pending"])
                and not cents(row["debits_pending"]), "duplicate account or pending balance")
        balances[code] = [cents(row["debits"]), cents(row["credits"])]
    return balances


def verify_report(verifier, bundle, receipt, key, oid, *, output=None):
    # Never run a command string supplied by the producer. Pin the key and
    # certificate independently of the bundle under review.
    require(transport.DIGEST.fullmatch(key) and transport.DIGEST.fullmatch(oid)
            and all(p.is_file() and not p.is_symlink() for p in (bundle, receipt)),
            "missing report bundle, receipt or invalid trust anchor")
    result = verifier.run(["report", bundle, "--key", key, "--receipt", receipt,
                           "--expect", oid, "--json"], bundle.parent)
    if output is not None:
        persist(output, result.stdout)
    data = json.loads(result.stdout, object_pairs_hook=unique)
    require(data["v"] == 1 and data["tool"] == "fa-verify" and data["command"] == "report",
            "bad verifier envelope")
    return result.returncode, data


def verified_checks(verifier, bundle, receipt, key, oid, *, output=None):
    code, valid = verify_report(verifier, bundle, receipt, key, oid, output=output)
    checks = valid["checks"]
    # fa-verify's production receipt identifies the signer by checkpoint::signer_key_id.
    signer = tl.blake3_hex(b"fa:signer-key:v1" + bytes.fromhex(key))
    require(code == 0 and valid["verdict"] == "verified" and checks
            and all(c["result"] == "pass" for c in checks)
            and [c["detail"]["signed_by"] for c in checks if c["check"] == "production_receipt"
                 and c["scope"] == "signature"] == [signer], "offline verification failed")
    return checks


def portable(book, report, verifier, *, check_tamper=False, name="march"):
    checkpoint = book.one("checkpoint", "create", "--grant", "witness", event="checkpoint_created")
    key = checkpoint["public_key"]
    require(checkpoint["book"] == book.id and checkpoint["through_seq"] >= report["known_at"],
            "checkpoint does not cover this book and prefix")
    directory = book.directory
    # The extended regulatory stock can coexist with the original March certificate.
    prefix = "" if name in ("march", "income") else name + "."
    bundle, receipt = directory / f"{name}.fab", directory / (prefix + "production.receipt")
    export = book.one("bundle", "produce", "--certificate", directory / f"{name}.cert",
                      "--out", bundle, "--receipt-out", receipt, event="bundle_produced")
    require(export["scope"] == "report" and export["checkpoint_public_key"] == key
            and export["byte_len"] == bundle.stat().st_size, "incorrect bundle or trust root")
    checks = verified_checks(verifier, bundle, receipt, key, report["oid"],
                             output=directory / (prefix + "verified.json"))
    if "trial" in report:
        proof, = [c["detail"] for c in checks if c["check"] == "report_bundle"]
        require(proof["bundle_digest"] == export["digest"] and proof["certificate_digest"] == report["oid"]
                and proof["known_at"] == report["known_at"] and proof["report_mode"] == "stock"
                and proof["rows"] == len(report["trial"]) and proof["output_digest"] == report["output_digest"],
                "portable trial balance belongs to a different report")
    if check_tamper:
        changed = bytearray(bundle.read_bytes())
        changed[len(changed) // 2] ^= 1
        wrong = persist(directory / (prefix + "one-byte-change.fab"), changed)
        code, failed = verify_report(verifier, wrong, receipt, key, report["oid"],
                                     output=directory / (prefix + "tampered.json"))
        require(code == 8 and failed["verdict"] == "failed", "expected exit 8 for altered bundle")
    return dict(verifier=verifier.pin, digest=export["digest"], checkpoint=checkpoint["oid"],
                public_key=key, bundle=bundle.name, receipt=receipt.name,
                checks=len(checks), tamper_checked=check_tamper)

def signed(amount):
    return -cents(amount[1:]) if amount.startswith("-") else cents(amount)


def tax_adjustment(book, accounts, report, *, adjusted=False):
    # For this scenario, regulated GAAP equals FERC. The separate sensitivity
    # below never enters this native parent. Assume 25% extra depreciation.
    layer = prepare(book.binary, book.directory.parent / ("adjusted-tax" if adjusted else "tax"), accounts)
    certificate = "adjusted.cert" if adjusted else "march.cert"
    parent = ("--parent-book", book.path, "--parent-certificate", book.directory / certificate)
    anchor = layer.one("recon", "anchor", *parent, "--grant", "schema_change",
                       event="adjustment_layer_anchored")
    require(anchor["parent_book_id"] == book.id and anchor["parent_known_at"] == report["known_at"]
            and anchor["layered_book_id"] == layer.id, "tax anchor differs from March certificate")
    extra = round(Fraction(report["trial"]["403"][0], 4))
    require(extra > 0, "additional tax depreciation rounds to zero")
    reason = "M1-TEMP-DEPRECIATION"
    intent = dict(effective_date=DATE, idempotency_key="synthetic-tax-march",
                  description="Synthetic additional tax depreciation",
                  legs=[leg("debit", "403", extra), leg("credit", "108", extra)])
    file = save(layer.directory / "adjustment.json", intent)
    source = save(layer.directory / "assumption.json", dict(
        reason="TaxBasis", native_reason=reason, parent_certificate=report["oid"],
        assumption="additional quarter of book depreciation", extra_cents=extra))
    doc, _ = upload(layer, source, "application/json")
    posted = layer.one("recon", "post", "--reason-code", reason, "--rule-oid", doc["oid"],
                       "--intent", file, "--evidence", doc["oid"], event="posted")
    require(posted["vid"] == entry(layer.id, intent["idempotency_key"]), "wrong tax entry")
    recon = layer.one("recon", "book-to-book", "--period", PERIOD, *parent,
                      event="book_to_book_reconciled")
    require(recon["parent_book_id"] == book.id and recon["parent_known_at"] == report["known_at"]
            and recon["layered_book_id"] == layer.id and recon["period"] == PERIOD
            and recon["layered_known_at"] == posted["recorded_at"]
            and recon["effective_through"] == DATE, "different tax reconciliation scope")
    expected = {k: dr - cr for k, (dr, cr) in report["trial"].items()}
    changes = {"403": extra, "108": -extra}
    result = {}
    for r in recon["rows"]:
        code = r["code"]
        require(code not in result and r["unit"] == "USD" and signed(r["parent_net"]) == expected.get(code, 0)
                and signed(r["adjustments_net"]) == changes.get(code, 0)
                and signed(r["layered_net"]) == expected.get(code, 0) + changes.get(code, 0),
                f"unexplained book-to-book difference on {code}")
        if code in changes:
            explanation, = r["explanations"]
            require(explanation["reason_code"] == reason and explanation["permanent"] is False
                    and explanation["rule_version_oid"] == doc["oid"] and explanation["entry"] == posted["vid"]
                    and signed(explanation["net_delta"]) == changes[code],
                    "reason lost on tax reconciliation")
        else:
            require(not r["explanations"], "unexpected tax adjustment")
        result[code] = signed(r["layered_net"])
    require(expected.keys() == result.keys(), "incomplete tax reconciliation")
    save(layer.directory / "reconciliation.json", recon)
    return layer, dict(bridge_digest=recon["bridge_digest"], reason="TaxBasis", native_reason=reason,
                       rule=doc["oid"], entry=posted["vid"], parent_certificate=report["oid"],
                       adjustment_cents=extra, net_cents=result)


def analysis(report, tax, *, other_cash_uses=0):
    net = {k: dr - cr for k, (dr, cr) in report["trial"].items()}
    revenue, operating, depreciation = -net["489.2"], net["853"], net["403"]
    debt, equity = -net["432"], -net["419.1"]
    require(net["107"] == debt + equity and net["131"] == revenue - operating - other_cash_uses
            and net["108"] == -depreciation, "regulatory bridge did not tie")
    income = revenue - operating - depreciation + debt + equity
    tax_income = -sum(tax["net_cents"][k] for k in ("489.2", "853", "403", "432", "419.1"))
    require(income - tax_income == tax["adjustment_cents"], "unexplained income residual")
    return dict(units="USD cents", regulatory=dict(cwip_added=net["107"], afudc_debt=debt,
                afudc_equity=equity, operating_income=revenue-operating-depreciation),
                gaap=dict(assumption="regulated, same book basis", pretax_income=income),
                sensitivity=dict(assumption="remove equity AFUDC only, hold debt constant",
                                 reason=REASONS[1], pretax_income=income-equity, cwip_added=debt,
                                 native_reason_qualified=False),
                tax=dict(illustrative_income=tax_income, extra_depreciation=tax["adjustment_cents"]),
                investor=dict(transport_revenue=revenue, cash_operating_surplus=revenue-operating,
                              noncash_financing_credit=debt+equity,
                              cash_operating_margin_bps=round(Fraction((revenue-operating)*10000, revenue))))


def run_months(root, fa, compiler, samples, verifier=None, *, check_tamper=False, paths=None,
               basis_inputs=None, recovery=False, daemon=None, late_depreciation=None, receipts=None,
               ledger=None, revised_ledger=None):
    require(ledger is None or (samples == 1 and not paths and receipts is None),
            "supply one transportation source for one fresh month")
    require(receipts is None or (samples == 1 and not paths), "use one month or retained inputs")
    if revised_ledger is not None:
        require(ledger is not None and transport.canonical(ledger) != transport.canonical(revised_ledger),
                "a transport revision needs original receipts and a real change")
    closing_requested = late_depreciation is not None or revised_ledger is not None
    if closing_requested:
        from closing import check_cents, close_month
    if late_depreciation is not None:
        check_cents(late_depreciation)
    gas = chart("201", compiler)
    oil = chart("352", compiler)
    summaries = []
    for i in range(samples):
        directory = root / f"episode-{i:02}"
        directory.mkdir(mode=0o700)
        book = prepare(fa, directory / "regulatory", gas)
        if i == 0:
            prepare(fa, root / "oil", oil, period=False)
        requests, balances = scenario(book.directory, book.id, compiler, i, paths, receipts, ledger)
        # Size and prepare every feed before any document upload or posting.
        staged = [stage_feed(book, r) for r in requests]
        prepared = revenue = None
        if revised_ledger is not None:
            import revision
            (revenue, native), = [(r, d["native"]) for r, d in zip(requests, staged, strict=True)
                                  if "transport" in r]
            prepared = revision.prepare(book, ledger, revised_ledger, revenue, native, compiler)
        schedules = {}
        if recovery and i == 0:
            from recovery import schedule
            schedules = {j: schedule(compiler, 42+j) for j in range(2)}
        with daemon.writer(book) if daemon else nullcontext():
            entries = [post(book, r, schedule=schedules.get(j), daemon=daemon, staged=staged[j])
                       for j, r in enumerate(requests)]
        report = certified(book, balances)
        tax_layer, tax = tax_adjustment(book, gas, report)
        offline = portable(book, report, verifier, check_tamper=check_tamper) if verifier else None
        output = dict(sample=i, book=book.id, entries=entries, certificate=report, tax=tax,
                      analysis=analysis(report, tax), offline=offline)
        if prepared:
            from closing import tax_proof
            tax_proof(book, tax_layer, tax, dict(book=book.id, certificate=report["oid"], offline=offline,
                      known_at=report["known_at"], net={k: d-c for k, (d, c) in balances.items()}), verifier)
        output["feeds"] = [dict(entry=vid, **{k: row["native"][k] for k in
                                ("batch_key", "detail_rows", "summary_legs", "encoded_bytes", "document_oid")})
                           for vid, row in zip(entries, staged, strict=True)]
        if ledger is not None:
            revenue, = [r for r in requests if "transport" in r]
            dispatch = book.directory / (revenue["entry"] + ".pending")
            output["transport"] = dict(revenue["transport"], entry=revenue["entry"],
                                       pending_blake3=tl.blake3_hex(dispatch.read_bytes()))
        if schedules:
            output["recovery"] = list(schedules.values())
        if i == 0 and basis_inputs is not None:
            from basis import compare
            output["basis"] = compare(book, gas, output, basis_inputs, verifier, tax_layer)
        if i == 0 and closing_requested:
            depreciation, = [r for r in requests if ":fa.dep:" in r["detail"]["batch_key"]]
            output["close"] = close_month(book, gas, output, basis_inputs, verifier, tax_layer,
                                          late_depreciation, depreciation, compiler,
                                          prepared=prepared, revenue_feed=revenue)
        save(directory / "month.json", output)
        summaries.append(output)
    result = dict(mode=("retained-simulation" if paths else "outbox-differential" if compiler else "fa-only"),
                simulation=True, independent_review=False, admission="NOT-RUN",
                fa=fa.pin, compiler=compiler.pin if compiler else None,
                charts={"201": len(gas), "352": len(oil)}, episodes=len(summaries),
                differential_episodes=len(summaries) if compiler else 0,
                entries=sum(len(s["entries"]) for s in summaries), first=summaries[0])
    if revised_ledger is not None:
        result["month_blake3"] = tl.blake3_hex(encode(summaries[0]))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fa", type=Path, required=True)
    parser.add_argument("--fa-blake3", required=True)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--compiler", type=Path)
    group.add_argument("--reference", action="store_true", help="FA only, no Rust or shadow claims")
    parser.add_argument("--compiler-blake3")
    parser.add_argument("--outbox", type=Path, nargs=4,
                        help="four retained March simulation files, signature secret via stdin")
    parser.add_argument("--receipts-cents", type=Path, metavar="FILE",
                        help="replace the March transportation example with a JSON list of positive cents")
    parser.add_argument("--transport-ledger", type=Path, metavar="FILE",
                        help="fold identified March gas-day receipts into two traceable FA money legs")
    parser.add_argument("--transport-revision", type=Path, metavar="FILE",
                        help="supply a corrected full receipt set for a post-close March comparison")
    parser.add_argument("--verifier", type=Path)
    parser.add_argument("--verifier-blake3")
    parser.add_argument("--samples", type=int, default=1)
    parser.add_argument("--recovery", action="store_true",
                        help="exercise a lost acknowledgement and late commit on the first two feeds")
    parser.add_argument("--late-depreciation-cents", type=int, metavar="CENTS",
                        help="close the first March, simulate an approved catch-up and compare both versions")
    parser.add_argument("--basis", nargs="?", const=True, type=Path, metavar="INPUTS.json",
                        help="compare GAAP adjustments on the first month, optionally with scenario cents")
    parser.add_argument("--scratch", type=Path, default=os.environ.get("BIG_SCRATCH"))
    args = parser.parse_args()
    require(not args.outbox or (args.compiler and args.samples == 1),
            "retained simulation requires a compiler and exactly one episode")
    require(1 <= args.samples <= 50 and args.scratch and args.scratch.is_dir(),
            "provide a scratch directory and 1..50 samples")
    ledger = None
    if args.transport_ledger:
        require(not args.outbox and not args.receipts_cents and args.samples == 1,
                "supply one transportation source for one fresh month")
        ledger = transport.canonical(transport.load(args.transport_ledger))
    revised = None
    if args.transport_revision:
        revised = transport.canonical(transport.load(args.transport_revision))
        require(ledger is not None and ledger != revised,
                "a transport revision needs original receipts and a real change")
    receipts = None
    if args.receipts_cents:
        require(not args.outbox and args.samples == 1, "supply receipts only for one fresh simulation")
        with args.receipts_cents.open("rb") as stream:
            raw = stream.read(4097)
        require(len(raw) <= 4096, "oversize receipts file")
        receipts = json.loads(raw)
        receipt_rows(receipts)
    inputs = None
    if args.basis:
        from basis import DEFAULTS, check_inputs
        if args.basis is True:
            inputs = DEFAULTS
        else:
            with args.basis.open("rb") as stream:
                raw = stream.read(4097)
            require(len(raw) <= 4096, "oversize basis inputs")
            inputs = check_inputs(json.loads(raw, object_pairs_hook=unique))
    root = Path(tempfile.mkdtemp(prefix="fa-month-", dir=args.scratch.resolve()))
    print(f"Isolated simulation at {root}", file=sys.stderr, flush=True)
    fa = Executable(root, args.fa, "fa", args.fa_blake3, tl.blake3_file)
    compiler = (Executable(root, args.compiler, "compiler", args.compiler_blake3, tl.blake3_file)
                if args.compiler else None)
    verifier = (Executable(root, args.verifier, "fa-verify", args.verifier_blake3, tl.blake3_file)
                if args.verifier else None)
    result = run_months(root, fa, compiler, args.samples, verifier, paths=args.outbox,
                        basis_inputs=inputs, recovery=args.recovery,
                        late_depreciation=args.late_depreciation_cents, receipts=receipts, ledger=ledger,
                        revised_ledger=revised)
    save(root / "result.json", result)
    if "month_blake3" in result:
        print(f"Retain March BLAKE3 {result['month_blake3']} separately for recovery", file=sys.stderr)
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, RecursionError, subprocess.SubprocessError) as err:
        sys.exit(f"FA month stopped: {err}")
