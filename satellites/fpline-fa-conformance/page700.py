"""Attach a synthetic liquids Page 700 workpaper to a local FA statement issuance."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import tomllib

import monthly as m
from fa_process import Executable, encode, persist, require, save

SOURCE = m.ROOT / "fixtures/stamp/keystone_p700_2021_2025.toml"
MAP = m.ROOT / "registries/ferc_xbrl_concepts/2025-v0.toml"
SOURCE_SHA = "42eb838eb7f283db9e0bcae1022243c5dcfb92bd9f0177b951587ca6062f30e8"
MAP_SHA = "d964a25b7e076c756e639cc88d2545482153b5184348e051eeb69e426da67004"
LINES = {"1": "l1_om", "2": "l2_depr", "3": "l3_afudc_depr", "4": "l4_def_earn",
         "7c": "l7c_return", "8": "l8_tax", "9": "l9_total_cos", "10": "l10_revenue"}
CONTROLLER = "synthetic-controller"


def reconcile(row):
    require(all(type(v) is int for v in row.values()), "integer cents and quantities required")
    cells = {n: row[k] for n, k in LINES.items()}
    require(all(cells[k] > 0 for k in ("1", "2", "9", "10")), "missing monetary inputs")
    require(row["l11_barrels"] == row["p600_barrels"] > 0
            and row["l12_barrel_miles"] == row["p601_barrel_miles"] > 0,
            "cross-schedule throughput disagreement")
    cer = row["cer_barrels"]
    require(cer > 0 and abs(row["l11_barrels"] - cer) * 100 <= cer, "annual volume screen")
    # Reconcile the difference explicitly. Regulatory return and tax allowance
    # are components of the cost screen, not journal entries in this simulation.
    bridge = {n: cells[n] for n in ("3", "4", "7c", "8")}
    expenses = cells["1"] + cells["2"]
    require(expenses + sum(bridge.values()) == cells["9"], "unexplained cost-of-service residual")
    return dict(operating_expenses=expenses, revenue=cells["10"],
                operating_income=cells["10"] - expenses, regulatory_adjustments=bridge,
                total_cost_of_service=cells["9"], revenue_less_cos=cells["10"] - cells["9"])


def source(year):
    raw = SOURCE.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == SOURCE_SHA
            and hashlib.sha256(MAP.read_bytes()).hexdigest() == MAP_SHA, "unreviewed source revision")
    parsed = tomllib.loads(raw.decode())
    require(parsed["origin"] == "synthetic_m0_smoke_pending_bd118", "simulation only")
    rows = [r for r in parsed["year"] if r["year"] == year]
    require(len(rows) == 1, "missing or ambiguous source year")
    return rows[0]


def preflight(directory, book_id, compiler, year):
    row = source(year)
    preview = reconcile(row)
    date = f"{year}-12-31"
    packet = key = None
    if compiler:
        key = secrets.token_hex(32).encode()
        stamp = m.compiler_call(compiler, "page700", book_id, str(year), secret=key)
        require(stamp == m.compiler_call(compiler, "page700", book_id, str(year), secret=key),
                "Stamp rerender drift")
        canonical = bytes.fromhex(stamp["workpaper"])
        digest = m.tl.blake3_hex(canonical)
        require(canonical.startswith(b"fpline.stamp.draft.v1\0")
                and stamp["digest"] == "blake3:" + digest and stamp["draft_id"] == "drf_" + digest[:16]
                and stamp["source_sha256"] == SOURCE_SHA and stamp["concept_map_sha256"] == MAP_SHA
                and stamp["assurance"] == "screen-only" and stamp["watermark"].startswith("DRAFT")
                and len(stamp["flags"]) == 10 and all(v is False for v in stamp["flags"].values()),
                "draft binding or assurance mismatch")
        require(stamp["minor"] == {n: str(row[k]) for n, k in LINES.items()},
                "rendered amounts differ from the pinned workpaper")
        packet = stamp.pop("packet")
        save(directory / "stamp.json", stamp)
        for doc in packet["outbox"]:
            body = doc["body"]
            require(body["workpaper"]["workpaper_digest"] == stamp["digest"]
                    and set(body["evidence_refs"]) == {stamp["draft_id"], SOURCE_SHA},
                    "signed entry refers to a different draft")
        mime = "application/octet-stream"
    else:
        # No generated Stamp ID or claim of a Rust fold in this path.
        canonical = encode(dict(synthetic=True, source_sha256=SOURCE_SHA, status="reference only",
                                page=700, form=6, annual=row, units="USD cents and physical counts"))
        digest = m.tl.blake3_hex(canonical)
        mime = "application/json"
    file = persist(directory / "page700.workpaper", canonical)
    flows = (("om", "610", "SIM-CASH", row["l1_om"]),
             ("dep", "610", "31", row["l2_depr"]),
             ("rev", "SIM-CASH", "600", row["l10_revenue"]))
    inputs = {f"fpline1:sim.w7kq2ma.{year:08x}:fa.{slot}:RC:{m.ENTITY}.A:PM{year}-12:g0":
              [m.leg("debit", dr, amount), m.leg("credit", cr, amount)]
              for slot, dr, cr, amount in flows}
    requests, balances = m.preflight(directory, book_id, compiler, inputs, packet, key, date,
                                     command="compile-oil", source_binding=digest)
    return preview, requests, balances, file, mime, digest


def amounts(statement, period):
    column, = statement["columns"]
    require(column["periods"] == [period] and column["mode"] == "activity"
            and statement["name"] == "income-statement", "statement scope mismatch")
    result = {}
    for line in statement["lines"]:
        value, = line["amounts"]
        if line["unit"] != "USD":
            require(value.split()[0].replace(".", "").strip("0") == "", "unexpected foreign balance")
            continue
        require(line["code"] not in result, "duplicate statement line")
        result[line["code"]] = m.signed(value)
    return result


def issue(book, period, certificate, doc, report):
    path = book.directory
    draft = book.one("statement", "issue", "--certificate", "C:" + certificate["oid"],
                     "--for", period, "--issued-to", "other", "--document", doc["oid"],
                     "--key", "synthetic-page700-" + period, "--dry-run", event="statement_issuance_plan")
    planned = draft["issuance"]
    require(planned["certificate"] == certificate["oid"] and planned["document"] == doc["oid"]
            and planned["certified_at"] == report["known_at"] and planned["period"] == period
            and planned["definition_digest"] == report["definition_digest"]
            and planned["ordinal"] == 1 and planned["issued_to"] == "other"
            and planned["recorded_at"] is None and draft["scope"] == "statement-issuance-proposal"
            and draft["principal"] == m.principal("operator")[::-1].hex(), "wrong issuance scope")
    plan = persist(path / "issue.plan", draft["bytes"].encode("ascii"))
    approval = book.one("approve", "--proposal", draft["proposal_digest"], "--as", CONTROLLER,
                        principal=CONTROLLER, event="approved")
    require(approval["approved_digest"] == draft["proposal_digest"]
            and approval["already_recorded"] is False, "wrong issuance approval")
    save(path / "issue.pending", dict(book=book.id, pin=book.binary.pin, proposal=draft["proposal_digest"],
                                      issuance=planned, approval=approval["approval_vid"]))
    committed = book.one("statement", "issue", "--plan", plan, "--approval", approval["approval_vid"],
                         event="statement_issued")
    row = committed["issuance"]
    require(committed["already_recorded"] is False and row["approvals"] == 1
            and row["principal"] == draft["principal"] and row["control_entry"]
            and row["recorded_at"] > row["certified_at"]
            and all(row[k] == v for k, v in planned.items() if v is not None),
            "issuance changed after planning")
    listed = book.one("statement", "issuances", "--for", period, event="statement_issuances")
    require(listed["issuances"] == [row], "unexpected issuance history")
    save(path / "issue.receipt", row)
    return row


def later_charge(book, year, issued, amount):
    """Model an operating cost discovered after issuance, still in the open period."""
    file = save(book.directory / "late-source.json",
                dict(synthetic=True, reason="late operating charge", cents=amount,
                     after_issuance=issued["issuance"], original_certificate=issued["certificate"]))
    doc, _ = m.upload(book, file, "application/json")
    key = f"sim-late-{year}"
    intent = save(book.directory / "late.json", dict(
        effective_date=f"{year}-12-31", idempotency_key=key, description="Synthetic late charge",
        legs=[m.leg("debit", "610", amount), m.leg("credit", "SIM-CASH", amount)]))
    plan_path = book.directory / "late.plan"
    plan = book.one("post", "--intent", intent, "--evidence", doc["oid"],
                    "--dry-run", "--plan-out", plan_path, event="plan")
    require(plan["idempotency_key"] == key.encode().hex()
            and plan["principal"] == m.principal("operator")[::-1].hex()
            and plan["period"] == issued["period"] and plan["effective_date"] == f"{year}-12-31"
            and [(leg["account"], leg["side"], leg["amount"]) for leg in plan["legs"]]
            == [("610", "debit", m.usd(amount)), ("SIM-CASH", "credit", m.usd(amount))],
            "unexpected late-charge plan")
    receipt = book.commit_once(plan_path, dict(book=book.id, pin=book.binary.pin,
        entry=m.entry(book.id, key), principal="operator", period=issued["period"], key=key,
        source=doc["doc_commit"], proposal_digest=plan["proposal_digest"],
        plan_digest=plan["plan_digest"], certificate_digest=plan["certificate_digest"]),
        external_feed=False)
    require(receipt["recorded_at"] > issued["recorded_at"], "late cost did not follow issuance")
    return receipt["vid"]


def run_year(root, fa, compiler, verifier, year, *, late_cost=0):
    require(type(late_cost) is int and 0 <= late_cost <= 10**12, "invalid synthetic late cost")
    # A single P12 summary of the annual fixture, not twelve invented monthly observations.
    directory = root / f"fy{year}"
    accounts = m.chart("352", compiler) + [dict(code="SIM-CASH", name="Simulation cash", type="Asset",
                                                unit="USD", normal_balance="debit")]
    book = m.prepare(fa, directory, accounts, period=False)
    period = f"FY{year}-P12"
    book.one("period", "create", "--fiscal-year", str(year), event="periods_created")
    opened = book.one("period", "open", period, event="period_transitioned")
    require(opened["period"] == period and opened["to"] == "Open", "wrong period")
    preview, requests, trial, file, mime, digest = preflight(directory, book.id, compiler, year)
    doc, review = m.upload(book, file, mime)
    entries = [m.post(book, r, date=f"{year}-12-31", period=period) for r in requests]
    balance = m.certified(book, trial, period=period, name="trial")
    path = directory / "income.cert"
    args = ("statement", "income-statement", "--for", period)
    original, cert = book.call(*args, "--certificate-out", path)
    raw = (directory / f"{book.ordinal:04}.ndjson").read_bytes().splitlines(keepends=True)[0]
    report = original["data"]
    certificate = cert["data"]
    require(original["event"] == "statement" and cert["event"] == "report_certificate"
            and certificate["known_at"] == report["known_at"], "missing retained statement")
    lines = amounts(report, period)
    require(lines == {"revenue": preview["revenue"], "expense": preview["operating_expenses"],
                      "net_income": preview["operating_income"]}, "native income differs from workpaper")
    row = issue(book, period, certificate, doc, report)
    change = None
    if late_cost:
        vid = later_charge(book, year, row, late_cost)
        current = book.one(*args, event="statement")
        updated = amounts(current, period)
        require(current["known_at"] > row["recorded_at"]
                and updated == dict(lines, expense=lines["expense"] + late_cost,
                                    net_income=lines["net_income"] - late_cost),
                "unexpected change to current income")
        change = dict(entry=vid, cents=late_cost, current=updated, current_known_at=current["known_at"])
    read = book.one("document", "read", row["document"], event="document_read")
    require(read["oid"] == doc["oid"] and read["doc_commit"] == doc["doc_commit"]
            and read["kind"] == "Workpaper" and read["grade"] == "AgentUpload" and read["view"] == "full"
            and m.tl.blake3_hex(bytes.fromhex(read["bytes_hex"])) == digest
            and bytes.fromhex(read["bytes_hex"]) == file.read_bytes(), "issued workpaper changed")
    replay = book.one("replay", path, event="statement")
    replay_bytes = (directory / f"{book.ordinal:04}.ndjson").read_bytes()
    require(raw == replay_bytes and replay == report, "reopened statement replay differs")
    history = book.one(*args, "--as-originally-reported", event="statement")
    require(history == report, "as-issued historical statement drift")
    offline = m.portable(book, dict(oid=certificate["oid"], known_at=report["known_at"]),
                         verifier, name="income")
    result = dict(year=year, book=book.id, synthetic=True, period=period, summary="annual amounts in P12",
                  mode="stamp-outbox" if compiler else "fa-only", independent_review=False,
                  workpaper_blake3=digest, review=review, issuance=row, entries=entries, trial=balance,
                  statement=lines, reconciliation=preview, units="USD cents", offline=offline,
                  late_cost=change)
    save(directory / "result.json", result)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("fa", "verifier"):
        parser.add_argument("--" + name, type=Path, required=True)
        parser.add_argument("--" + name + "-blake3", required=True)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--compiler", type=Path)
    group.add_argument("--reference", action="store_true", help="FA and reference workpaper only")
    parser.add_argument("--compiler-blake3")
    parser.add_argument("--year", type=int, choices=range(2021, 2026))
    parser.add_argument("--late-cost-cents", type=int, default=0,
                        help="post a synthetic expense after issuance and compare both views")
    parser.add_argument("--scratch", type=Path, default=os.environ.get("BIG_SCRATCH"))
    args = parser.parse_args()
    require(args.scratch and args.scratch.is_dir(), "provide scratch directory")
    root = Path(tempfile.mkdtemp(prefix="fa-p700-", dir=args.scratch.resolve()))
    print(f"Private simulation at {root}", file=sys.stderr, flush=True)
    fa = Executable(root, args.fa, "fa", args.fa_blake3, m.tl.blake3_file)
    verifier = Executable(root, args.verifier, "fa-verify", args.verifier_blake3, m.tl.blake3_file)
    compiler = (Executable(root, args.compiler, "compiler", args.compiler_blake3, m.tl.blake3_file)
                if args.compiler else None)
    years = [args.year] if args.year else range(2021, 2026)
    rows = [run_year(root, fa, compiler, verifier, y, late_cost=args.late_cost_cents) for y in years]
    summary = dict(fa=fa.pin, verifier=verifier.pin, compiler=compiler.pin if compiler else None,
                   source_sha256=SOURCE_SHA, mode=rows[0]["mode"], admission="NOT-RUN",
                   years=[r["year"] for r in rows], offline_checks=sum(r["offline"]["checks"] for r in rows),
                   entries=sum(len(r["entries"]) for r in rows), results=rows)
    save(root / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
        sys.exit(f"FA Page 700 stopped: {exc}")
