"""Real-binary two-process E2E harness for Wave-23 wired domain engines:
  1. BD-074: `fpline-cos::cos` (with blank-zero rule + incomplete refusal 270) and
     `fpline-cos::cohort::CohortDeclaration::evaluate` (omission-flip detection).
  2. BD-078: `fpline-regscreen::pct_source::assess_pct` (admitted rate + Page 700 line 9
     selections + wrong pinned selection_fingerprint refusal).
  3. BD-085: `fpline-regscreen::ror_interval::screen` (3-member Form 2 population with
     exact C1/C2/C3 construction cards, $50M floor exclusion, live `--rank` success,
     median-spanning `--rank` 271 refusal, and earned_equity_return 103 refusal).
  4. BD-052: `fpline-harvest::ecollection` (`filing.ingest --record-kind ecollection_rss`
     + `ratebase.screen --recipe ecollection_feed` rollover continuity, `--as-of` cut
     isolation, and SHA-256 mismatch 247 refusal) + final `replay.verify`.
"""

from __future__ import annotations

import hashlib
import json
import os
import struct
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from email.utils import format_datetime
from pathlib import Path
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
PRINCIPAL = "operator-local"
DAY = 86_400
P700_LINES = ["1", "2", "3", "4", "7c", "8", "9"]
FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd074.078.085.052.live_engines_fault_lib.v1")


def _b3_hex(data: bytes) -> str:
    return tl.blake3_bytes(data).split(":", 1)[1]


def _b3_raw(data: bytes) -> bytes:
    return bytes.fromhex(_b3_hex(data))


def _h(label: str) -> str:
    return _b3_hex(label.encode("utf-8"))


def _unix(y: int, m: int, d: int) -> int:
    return int(datetime(y, m, d, 0, 0, 0, tzinfo=timezone.utc).timestamp())


def _short_tmp_parent() -> str | None:
    cur = os.environ.get("TMPDIR", "/tmp")
    return "/tmp" if len(cur) > 70 else None


def _ror_cell_binding_digest(
    cell_id: str,
    term: str,
    position: str,
    part_201: str,
    cid: str,
    period_kind: str,
    p_a: int,
    p_b: int | None,
    page: str,
    line: str,
    column: str | None,
    parser: str,
    parser_ver: str,
    source_shas: list[str],
) -> str:
    """Exact replica of `fpline-regscreen::ror_interval::identity::binding` (`fpline.ror-cell-binding/1\\0`)."""
    out = bytearray(b"fpline.ror-cell-binding/1\0")

    def put_bytes(b: bytes) -> None:
        out.extend(struct.pack("<Q", len(b)))
        out.extend(_b3_raw(b))

    def put_text(s: str) -> None:
        put_bytes(s.encode("utf-8"))

    term_tags = {
        "operating_income": 0,
        "income_tax_allowance": 1,
        "net_utility_plant": 2,
        "adit": 3,
        "working_capital": 4,
        "regulatory_assets": 5,
        "regulatory_liabilities": 6,
        "cwip": 7,
    }
    pos_tags = {"annual": 0, "opening": 1, "closing": 2}

    put_text(cell_id)
    if term.startswith("worksheet:"):
        out.append(8)
        put_text(term.split(":", 1)[1])
    else:
        out.append(term_tags[term])
    out.append(pos_tags[position])
    put_text(part_201)
    # FilingRespondent::Cid
    out.append(0)
    put_text(cid)
    # FilingForm::Form2
    out.append(0)
    if period_kind == "instant":
        out.append(0)
        out.extend(struct.pack("<q", p_a))
    else:
        assert p_b is not None
        out.append(1)
        out.extend(struct.pack("<q", p_a))
        out.extend(struct.pack("<q", p_b))
    # FilingLocator::PageLine
    out.append(0)
    put_text(page)
    put_text(line)
    if column is None:
        out.append(0)
    else:
        out.append(1)
        put_text(column)
    put_text(parser)
    put_text(parser_ver)
    sorted_shas = sorted(bytes.fromhex(h) for h in source_shas)
    out.extend(struct.pack("<Q", len(sorted_shas)))
    for sb in sorted_shas:
        out.extend(sb)
    return _b3_hex(bytes(out))


def _rss_doc(items: list[tuple[str, str, str, str]]) -> str:
    body = []
    for fid, cid, pub_rfc, iso in items:
        body.append(
            f'<item><guid isPermaLink="false">g-{fid}</guid><link>https://ferc.gov/</link>'
            f"<title>Synthetic Pipe {cid}</title><description>Form 6Q</description>"
            f"<pubDate>{pub_rfc}</pubDate><a10:updated>{iso}</a10:updated>"
            f'<ferc:xbrlFiling xmlns:ferc="https://ferc.gov">'
            f"<ferc:FilingID>{fid}</ferc:FilingID><ferc:CID>{cid}</ferc:CID>"
            f"<ferc:CpaCertRequired>False</ferc:CpaCertRequired><ferc:CpaCertUploaded>False</ferc:CpaCertUploaded>"
            f"<ferc:FormName>Form 6Q</ferc:FormName><ferc:Period>Q3</ferc:Period>"
            f"<ferc:PrivilegedAccessionNumber></ferc:PrivilegedAccessionNumber>"
            f"<ferc:Status>Accepted</ferc:Status><ferc:SubmittedOn>12/2/2026 5:54:36 PM</ferc:SubmittedOn>"
            f"<ferc:Year>2026</ferc:Year>"
            f'<ferc:xbrlFile file="{fid}-{cid}-Form_6Q-2026-Q3.xbrl" type="XBRL_INSTANCE_FILE" '
            f'url="https://ecollection.ferc.gov/api/DownloadDocument/{fid}/1?filename={fid}-{cid}-Form_6Q-2026-Q3.xbrl" availability="Public" />'
            f'<ferc:xbrlFile file="{fid}-{cid}-Form_6Q-2026-Q3.html" type="HTML_RENDERING" '
            f'url="https://ecollection.ferc.gov/api/DownloadDocument/{fid}/3?filename={fid}-{cid}-Form_6Q-2026-Q3.html" availability="Public" />'
            f"</ferc:xbrlFiling></item>"
        )
    return (
        '<?xml version="1.0" encoding="utf-8"?>'
        '<rss xmlns:a10="http://www.w3.org/2005/Atom" version="2.0"><channel>'
        "<title>Most Recent XBRL Filings Submitted</title><link>http://ferc.gov/</link>"
        f"<description>FERC</description>{''.join(body)}</channel></rss>"
    )


def _run_suite(repo_root: Path, out_log: Path, fplined_bin: str, fpline_bin: str) -> dict[str, Any]:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    concept_sha = hashlib.sha256((repo_root / "registries/ferc_xbrl_concepts/2025-v0.toml").read_bytes()).hexdigest()
    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries" / "gates.toml"))
    excerpt = (repo_root / "crates/fpline-harvest/tests/fixtures/ecollection/rss-2026-12-02-first-item.xml").read_bytes()
    generated = []
    for i in range(650):
        stamp = datetime.fromtimestamp(1796253900 - i, tz=timezone.utc)
        generated.append((str(600000 + i), "C000999", format_datetime(stamp), stamp.isoformat()))
    large = _rss_doc(generated).replace("Synthetic Pipe", "Synthetic Pipe " + "x" * 600).encode()
    fix_dig = tl.blake3_bytes(f"w23-live-engines:{concept_sha}".encode("utf-8") + excerpt + large)
    git_label, commit_dig = tl.commit_digest(str(repo_root), [lock_dig, reg_dig, fplined_dig])

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": fix_dig,
        "mutation_library": FAULT_LIB_DIGEST,
        "registry": reg_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-074",
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests/e2e/bd074_078_085_052_live_engines"),
        build_profile="debug",
        start_inputs=start_inputs,
        git_label=git_label,
    )

    def emit_step(
        step_id: str,
        elapsed_ms: float,
        cond: bool,
        decision: str,
        why: str | None = None,
        exec_rec: dict[str, Any] | None = None,
        refusal: dict[str, str] | None = None,
    ) -> None:
        writer.emit(
            step=step_id,
            inputs={},
            expected={"t": "bool", "v": True, "src": "spec:BD-074"},
            observed={"t": "bool", "v": cond},
            cmp_op="eq",
            verdict="PASS" if cond else "FAIL",
            decision=decision,
            reason=None if cond else ((why or f"{step_id} failed")[:500]),
            refusal=refusal,
            fault=None,
            exec_rec=exec_rec,
            elapsed_ms=elapsed_ms,
        )

    with tempfile.TemporaryDirectory(prefix="fpl_w23_", dir=_short_tmp_parent()) as td:
        tmp = Path(td)
        data_dir = tmp / "data"
        sock_path = tmp / "fplined.sock"
        cred_path = tmp / "op.cred.json"
        owner_cred = tmp / "owner.cred.json"
        ci_cred = tmp / "ci.cred.json"
        files_dir = tmp / "files"
        files_dir.mkdir()
        proc: subprocess.Popen[bytes] | None = None
        try:
            t0 = time.monotonic()
            proc = km._start_daemon(fplined_bin, data_dir, sock_path, cred_path, owner_cred, ci_cred)
            cli = km.Client(sock_path, fpline_bin, fpline_dig)
            emit_step("daemon.start", (time.monotonic() - t0) * 1000.0, True, "accepted")

            def wfile(name: str, obj: dict[str, Any]) -> Path:
                p = files_dir / f"{name}.json"
                p.write_text(json.dumps(obj, separators=(",", ":")), encoding="utf-8")
                return p

            def make_use(venue_name: str, sources: list[str], terms: str) -> tuple[dict[str, Any], Path]:
                obj = {
                    "venue": {"type": "internal", "name": venue_name},
                    "form": "typed_value",
                    "sources": [{"source": s, "terms": terms} for s in sources],
                }
                return obj, wfile(f"use_{venue_name}", obj)

            def ingest_w(kind: str, subj: str, payload: dict[str, Any]) -> tuple[str, str]:
                pf = wfile(f"w_{subj}", payload)
                key = f"fpline1:{WORLD}:raw:w23:{subj}:NT:g0"
                ex, env, _, _, _ = cli.invoke(
                    cred_path,
                    ["filing", "ingest", "--record-kind", kind, "--subject", subj, "--payload-file", str(pf)],
                    "filing.ingest",
                    {"record_kind": kind, "subject": subj, "payload": payload},
                    key,
                )
                if ex != 0:
                    raise RuntimeError(f"ingest {kind}/{subj} failed rc={ex}: {env}")
                return env["data"]["canonical_id"], env["data"]["cas_root"]

            y24_s, y25_s, y26_s, y27_s = _unix(2024, 1, 1), _unix(2025, 1, 1), _unix(2026, 1, 1), _unix(2027, 1, 1)
            idx_25_s, idx_26_s, idx_27_s = _unix(2025, 7, 1), _unix(2026, 7, 1), _unix(2027, 7, 1)
            pub_24, pub_25, cut_ts = y25_s + 20 * DAY, y26_s + 20 * DAY, idx_26_s + 30 * DAY

            src_24 = hashlib.sha256(b"w23-form6-2024").hexdigest()
            src_25 = hashlib.sha256(b"w23-form6-2025").hexdigest()
            src_f2_a = hashlib.sha256(b"w23-form2-2025-a").hexdigest()
            src_f2_b = hashlib.sha256(b"w23-form2-2025-b").hexdigest()
            src_f2_c = hashlib.sha256(b"w23-form2-2025-c").hexdigest()
            src_card = hashlib.sha256(b"w23-ror-card-source").hexdigest()
            src_check = hashlib.sha256(b"w23-ror-independent-check").hexdigest()
            src_rate = hashlib.sha256(b"w23-tariff-rate").hexdigest()
            obs_pol = _h("w23-obs-pol")
            terms_dig = _h("w23-terms")
            all_sources = [src_24, src_25, src_f2_a, src_f2_b, src_f2_c, src_card, src_check, src_rate]

            # 1. Disclosure policy covering all four internal engine venues.
            t0 = time.monotonic()
            ingest_w("admitted_disclosure_policy", "pol-w23", {
                "epoch": 1,
                "worlds": [{"world": WORLD, "label": []}],
                "entitlements": [{
                    "id": "ent-w23", "principal": PRINCIPAL, "world": WORLD,
                    "compartments": ["internal"], "purposes": ["analysis"],
                    "access": "content", "validity": {"start": 0, "end": 4_000_000_000},
                }],
                "rights": [
                    {
                        "id": f"rg-{idx}", "source": src, "terms": terms_dig, "world": WORLD,
                        "recipients": [PRINCIPAL], "purposes": ["analysis"],
                        "venues": [
                            {"type": "internal", "name": "internal-cos"},
                            {"type": "internal", "name": "internal-cos-cohort"},
                            {"type": "internal", "name": "internal-pct"},
                            {"type": "internal", "name": "internal-ror"},
                        ],
                        "forms": ["typed_value"], "validity": {"start": 0, "end": 4_000_000_000},
                    }
                    for idx, src in enumerate(all_sources)
                ],
            })

            # ---- Engine 1: BD-074 (fpline-cos::cos + fpline-cos::cohort) ----
            def ingest_f_act(subj: str, cid: str, fid: str, p_s: int, p_e: int, pub: int, src: str) -> None:
                ingest_w("admitted_legal_fact", subj, {
                    "kind": "filing_act", "issuer": {"type": "transporter", "id": cid},
                    "instrument": {"identity": fid, "version": "original", "locator": f"filing/{fid}"},
                    "act": {"actor": "filer", "role": "officer", "world": WORLD, "at": pub, "receipt": _h(subj), "origin": "ingested"},
                    "payload": {"type": "clause", "locator": f"filing/{fid}/cover", "text_sha256": src},
                    "time": {"act_time": {"at": pub}, "effective": {"start": p_s, "end": p_e}, "publication_time": {"at": pub}, "record_time": {"source": "filing", "observed_at": pub, "offset_bound": 0}},
                    "status": "filed", "jurisdiction": "ica", "provenance": {"sources": [src]},
                    "input_restrictions": [{"kind": "source", "id": src, "label": [], "rights": [{"source": src, "terms": terms_dig}]}],
                    "confidentiality": [], "rights": [{"source": src, "terms": terms_dig}], "available_to_decider": {"at": pub},
                })

            ingest_f_act("act-f6-2024", "C001060", "f6-2024", y24_s, y25_s, pub_24, src_24)
            ingest_f_act("act-f6-2025", "C001060", "f6-2025", y25_s, y26_s, pub_25, src_25)

            def f6_cell(cid: str, p_s: int, p_e: int, line: str) -> dict[str, Any]:
                return {"respondent": cid, "form": "6", "period": {"start": p_s, "end": p_e}, "locator": {"type": "page_line", "page": "700", "line": line, "column": "current-year"}}

            def ingest_f6_money(subj: str, cid: str, fid: str, act_ref: str, p_s: int, p_e: int, pub: int, src: str, line: str, minor: int) -> None:
                ingest_w("admitted_filing_fact", subj, {
                    "world": WORLD, "key": {"cell": f6_cell(cid, p_s, p_e, line), "vintage": "originally_filed"},
                    "filing_id": fid, "filing_act_ref": act_ref,
                    "value": {"type": "money", "ccy": "USD", "minor": str(minor)},
                    "publication_time": {"at": pub}, "raw_token": str(minor), "source_sha256": src,
                    "extraction": {"parser": "xbrl", "parser_version": "v1"},
                    "rights": [{"source": src, "terms": terms_dig}],
                    "source_restrictions": {"rights": [{"source": src, "terms": terms_dig}]},
                    "admission_restrictions": {"rights": [{"source": src, "terms": terms_dig}]},
                    "available_to_decider": {"at": pub},
                })

            # 2025 Page 700 lines (line 3 is explicit blank nil handled by admitted blank_zero_rules!)
            for lc, amt in [("1", 30_000), ("2", 20_000), ("4", 5_000), ("7c", 25_000), ("8", 20_000), ("9", 100_000)]:
                ingest_f6_money(f"f6-25-l{lc}", "C001060", "f6-2025", "act-f6-2025", y25_s, y26_s, pub_25, src_25, lc, amt)
            ingest_w("admitted_filing_fact", "f6-25-l3-nil", {
                "world": WORLD, "key": {"cell": f6_cell("C001060", y25_s, y26_s, "3"), "vintage": "originally_filed"},
                "filing_id": "f6-2025", "filing_act_ref": "act-f6-2025",
                "value": {"type": "nil", "reason": "blank_zero_ok"},
                "publication_time": {"at": pub_25}, "raw_token": "   ", "source_sha256": src_25,
                "extraction": {"parser": "xbrl", "parser_version": "v1"},
                "rights": [{"source": src_25, "terms": terms_dig}],
                "source_restrictions": {"rights": [{"source": src_25, "terms": terms_dig}]},
                "admission_restrictions": {"rights": [{"source": src_25, "terms": terms_dig}]},
                "available_to_decider": {"at": pub_25},
            })
            # 2024 Page 700 line 9 for BD-078 PCT (2024 COS = $950.00 -> 2025 COS = $1,000.00 -> +5.263% COS change)
            ingest_f6_money("f6-24-l9", "C001060", "f6-2024", "act-f6-2024", y24_s, y25_s, pub_24, src_24, "9", 95_000)

            def mk_p700_rules(cid: str, fid: str, src: str, blank_rules: list[dict[str, Any]]) -> dict[str, Any]:
                return {
                    "filing_spec": {
                        "id": fid, "form": "6", "form_year": 2025, "rule_citation": "18 CFR 357.2",
                        "edition_date": "2025-01-01", "filer_test": "interstate oil carrier", "due_date_rule": "April 18",
                        "renderer_version": "0.1.0", "concept_map_version": "2025-v0", "concept_map_sha256": concept_sha,
                    },
                    "rules_version": "p700-v1", "construction": "cos-p700", "mapping_digest": _h(fid),
                    "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                    "vintage_policy": {"type": "latest_as_known_at", "at": cut_ts}, "respondent": cid,
                    "calendar_year": 2025, "reporting_utc_offset_seconds": 0,
                    "bindings": [{"line": lc, "cell": f6_cell(cid, y25_s, y26_s, lc), "extraction": {"parser": "xbrl", "parser_version": "v1"}} for lc in P700_LINES],
                    "blank_zero_rules": blank_rules,
                    "admission_restrictions": {"rights": [{"source": src, "terms": terms_dig}]},
                    "available_to_decider": {"at": pub_25},
                }

            ingest_w("admitted_p700_rules", "p700-complete", mk_p700_rules("C001060", "fsp_c1060_2025", src_25, [{
                "line": "3", "rule": "afudc-blank-zero", "nil_reason": "blank_zero_ok",
                "admission_restrictions": {"rights": [{"source": src_25, "terms": terms_dig}]},
                "available_to_decider": {"at": pub_25},
            }]))
            # Second respondent rules with NO committed facts (tests incomplete refusal + cohort omission flip)
            ingest_w("admitted_p700_rules", "p700-missing", mk_p700_rules("C001061", "fsp_c1061_2025", src_25, []))
            ingest_w("admitted_cos_cohort", "coh-2025", {
                "candidate_revision": "cand-w23",
                "cohort_registry_sha256": hashlib.sha256(b"w23-cohort-registry").hexdigest(),
                "rows": [
                    {"id": "row-complete", "rules_ref": "p700-complete", "source_snapshots": [src_25]},
                    {"id": "row-omitted", "rules_ref": "p700-missing", "source_snapshots": [src_25]},
                ],
                "admission_restrictions": {"rights": [{"source": src_25, "terms": terms_dig}]},
                "available_to_decider": {"at": pub_25},
            })
            emit_step("bd074.ingest_cos_witnesses", (time.monotonic() - t0) * 1000.0, True, "accepted")

            use_cos, use_cos_f = make_use("internal-cos", [src_25], terms_dig)
            use_coh, use_coh_f = make_use("internal-cos-cohort", [src_25], terms_dig)
            use_pct, use_pct_f = make_use("internal-pct", [src_24, src_25, src_rate], terms_dig)
            use_ror, use_ror_f = make_use("internal-ror", [src_f2_a, src_f2_b, src_f2_c, src_check, src_card], terms_dig)

            # Execute live fpline-cos::cos
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "page700", "--rules-id", "p700-complete", "--policy-id", "pol-w23", "--cut-unix-secs", str(cut_ts), "--disclosure-use-file", str(use_cos_f)],
                "ratebase.screen",
                {"recipe": "page700", "rules_id": "p700-complete", "policy_id": "pol-w23", "cut_unix_secs": cut_ts, "disclosure_use": use_cos},
                None,
            )
            d = env.get("data", {})
            ok = (
                ex == 0
                and d.get("engine") == "fpline-cos::cos"
                and d.get("computed_total_cents") == "100000"
                and d.get("filed_line9_cents") == "100000"
                and d.get("residual_cents") == "0"
                and d.get("within_one_dollar") is True
                and d.get("blank_rules_applied") == 1
            )
            emit_step("bd074.cos_live_blank_zero", ms, ok, "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            # Negative: incomplete Page 700 must refuse with 270
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "page700", "--rules-id", "p700-missing", "--policy-id", "pol-w23", "--cut-unix-secs", str(cut_ts), "--disclosure-use-file", str(use_cos_f)],
                "ratebase.screen",
                {"recipe": "page700", "rules_id": "p700-missing", "policy_id": "pol-w23", "cut_unix_secs": cut_ts, "disclosure_use": use_cos},
                None,
            )
            ok = ex == 3 and env.get("refusal", {}).get("code") == "FPLINE-REF-270"
            emit_step("bd074.cos_incomplete_refusal", ms, ok, "refused", None if ok else f"got rc={ex} env={env}", exec_r, {"code": "FPLINE-REF-270", "title": "FilingIncomplete"})

            # Execute live fpline-cos::cohort (proves omission_flips_threshold=True!)
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "cos_cohort", "--cohort-id", "coh-2025", "--policy-id", "pol-w23", "--cut-unix-secs", str(cut_ts), "--disclosure-use-file", str(use_coh_f)],
                "ratebase.screen",
                {"recipe": "cos_cohort", "cohort_id": "coh-2025", "policy_id": "pol-w23", "cut_unix_secs": cut_ts, "disclosure_use": use_coh},
                None,
            )
            d = env.get("data", {})
            ok = (
                ex == 0
                and d.get("engine") == "fpline-cos::cohort::CohortDeclaration::evaluate"
                and d.get("total") == 2
                and d.get("complete") == 1
                and d.get("incomplete") == 1
                and d.get("within_one_dollar") == 1
                and d.get("threshold") == "meets_target"
                and d.get("declared_population_threshold") == "below_target"
                and d.get("omission_flips_threshold") is True
                and d.get("incomplete_row_ids") == ["row-omitted"]
            )
            emit_step("bd074.cos_cohort_omission_flip", ms, ok, "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            # ---- Engine 2: BD-078 (fpline-regscreen::pct_source::assess_pct) ----
            t0 = time.monotonic()
            denom = {"id": "BASE-BBL-60F-GSV", "unit": "bbl", "definition": "liquid", "liq_basis": "gsv_60f", "source_ref": "api-mpms-11", "source_digest": _h("api-mpms-11")}

            def ingest_rate(subj: str, instr: str, start: int, end: int, status: str, mantissa: int) -> None:
                issued = start - 5 * DAY
                ingest_w("admitted_legal_fact", subj, {
                    "kind": "rate_component", "issuer": {"type": "transporter", "id": "C001060"},
                    "instrument": {"identity": instr, "version": "v1", "locator": f"tariff/{instr}"},
                    "act": {"actor": "transporter", "role": "officer", "world": WORLD, "at": issued, "receipt": _h(subj), "origin": "ingested"},
                    "payload": {"type": "rate", "schedule": "s1", "component": "c1", "value": {"ccy": "USD", "mantissa": str(mantissa), "scale": 4, "kind": "liq_volume", "basis_id": "BASE-BBL-60F-GSV"}},
                    "time": {"act_time": {"at": issued}, "effective": {"start": start, "end": end}, "publication_time": {"at": issued}, "record_time": {"source": "filing", "observed_at": issued, "offset_bound": 0}},
                    "status": status, "jurisdiction": "ica", "provenance": {"sources": [src_rate]},
                    "input_restrictions": [{"kind": "source", "id": src_rate, "label": [], "rights": [{"source": src_rate, "terms": terms_dig}]}],
                    "confidentiality": [], "rights": [{"source": src_rate, "terms": terms_dig}], "available_to_decider": {"at": issued},
                })

            # Prior rate = $1.0000/bbl (effective 2025-07-01..2026-07-01), Proposed rate = $1.2000/bbl (+20%)
            # COS 2024=$950 -> 2025=$1000 (+5.263%) -> gap = +14.737pp >= 10pp => above_threshold!
            ingest_rate("pct-prior-rate", "trf-prior-25", idx_25_s, idx_26_s, "final", 10_000)
            ingest_rate("pct-prop-rate", "trf-prop-26", idx_26_s, idx_27_s, "filed", 12_000)

            def pct_mov(s: int, e: int) -> dict[str, Any]:
                return {"carrier": "C001060", "origin": "o1", "destination": "d1", "tariff_item": "item-1", "customer_scope": {"all_customers": "all"}, "effective": {"start": s, "end": e}}

            def mk_pct_mapping(mid: str, bad_fp: str | None = None) -> dict[str, Any]:
                pr: dict[str, Any] = {"movement": pct_mov(idx_25_s, idx_26_s), "source": {"history_ref": "pct-prior-rate", "interval": {"start": idx_25_s, "end": idx_26_s}}, "schedule": "s1", "component": "c1", "denominator": denom}
                if bad_fp is not None:
                    pr["selection_fingerprint"] = bad_fp
                return {
                    "id": mid, "mapping_digest": _h(mid),
                    "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                    "vintage_policy": {"type": "latest_as_known_at", "at": cut_ts}, "index_year": 2026,
                    "reporting_utc_offset_seconds": 0, "movement": pct_mov(idx_26_s, idx_27_s),
                    "prior_rate": pr,
                    "proposed_rate": {"movement": pct_mov(idx_26_s, idx_27_s), "source": {"history_ref": "pct-prop-rate", "interval": {"start": idx_26_s, "end": idx_27_s}}, "schedule": "s1", "component": "c1", "denominator": denom},
                    "earlier_total": {"cell": f6_cell("C001060", y24_s, y25_s, "9"), "extraction": {"parser": "xbrl", "parser_version": "v1"}, "source_sha256s": [src_24]},
                    "later_total": {"cell": f6_cell("C001060", y25_s, y26_s, "9"), "extraction": {"parser": "xbrl", "parser_version": "v1"}, "source_sha256s": [src_25]},
                    "admission_restrictions": {"rights": [{"source": src_24, "terms": terms_dig}, {"source": src_25, "terms": terms_dig}, {"source": src_rate, "terms": terms_dig}]},
                    "available_to_decider": {"at": idx_26_s},
                }

            ingest_w("admitted_pct_source_mapping", "pct-map-live", mk_pct_mapping("pct-map-live"))
            ingest_w("admitted_pct_source_mapping", "pct-map-badfp", mk_pct_mapping("pct-map-badfp", bad_fp=_h("wrong-selection-fp")))
            emit_step("bd078.ingest_pct_witnesses", (time.monotonic() - t0) * 1000.0, True, "accepted")

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "pct", "--mapping-id", "pct-map-live", "--policy-id", "pol-w23", "--cut-unix-secs", str(cut_ts), "--require-complete", "--disclosure-use-file", str(use_pct_f)],
                "ratebase.screen",
                {"recipe": "pct", "mapping_id": "pct-map-live", "policy_id": "pol-w23", "cut_unix_secs": cut_ts, "require_complete": True, "disclosure_use": use_pct},
                None,
            )
            d = env.get("data", {})
            ok = (
                ex == 0
                and d.get("engine") == "fpline-regscreen::pct_source::assess_pct"
                and d.get("disposition") == "above_threshold"
                and d.get("rate_change_pct_exact") == "20/1"
                and d.get("cos_change_pct_exact") == "100/19"
                and d.get("gap_pp_exact") == "280/19"
            )
            emit_step("bd078.pct_source_live", ms, ok, "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "pct", "--mapping-id", "pct-map-badfp", "--policy-id", "pol-w23", "--cut-unix-secs", str(cut_ts), "--disclosure-use-file", str(use_pct_f)],
                "ratebase.screen",
                {"recipe": "pct", "mapping_id": "pct-map-badfp", "policy_id": "pol-w23", "cut_unix_secs": cut_ts, "disclosure_use": use_pct},
                None,
            )
            ok = ex == 3 and env.get("refusal", {}).get("code") == "FPLINE-REF-201"
            emit_step("bd078.pct_source_selection_mismatch", ms, ok, "refused", None if ok else f"got rc={ex} env={env}", exec_r, {"code": "FPLINE-REF-201", "title": "NoClaimInDomain"})

            # ---- Engine 3: BD-085 (fpline-regscreen::ror_interval::screen) ----
            t0 = time.monotonic()
            # 3 Form 2 respondents:
            #   C002001 (high ROR, eligible): C1=10B (100M USD), NOI=2B (20%) | C2=10.5B (19.05%) | C3=10.2B (19.61%)
            #   C002002 (low ROR, eligible):  C1=10B (100M USD), NOI=0.8B (8%) | C2=10.5B (7.62%) | C3=10.2B (7.84%)
            #   C002003 (excluded <= $50M):   C1=4B ($40M <= $50M floor!) -> ExcludedC1AtOrBelowFloor
            # Medians across 2 eligible (C002001 & C002002) are ~13-14%; neither interval spans the median => BOTH RANK!
            ror_members_data = [
                ("C002001", "f2-25-a", "act-f2-a", src_f2_a, {"noi": 2_000_000_000, "nup": 12_000_000_000, "adit": 2_000_000_000, "wc": 500_000_000, "ra": 200_000_000, "rl": 200_000_000, "ws": 200_000_000}),
                ("C002002", "f2-25-b", "act-f2-b", src_f2_b, {"noi": 800_000_000, "nup": 12_000_000_000, "adit": 2_000_000_000, "wc": 500_000_000, "ra": 200_000_000, "rl": 200_000_000, "ws": 200_000_000}),
                ("C002003", "f2-25-c", "act-f2-c", src_f2_c, {"noi": 500_000_000, "nup": 5_000_000_000, "adit": 1_000_000_000, "wc": 200_000_000, "ra": 100_000_000, "rl": 100_000_000, "ws": 100_000_000}),
            ]
            # Term definitions: (cell_id, term, position, part201, page, line)
            cell_defs = [
                ("noi", "operating_income", "annual", "400", "114", "26"),
                ("nup", "net_utility_plant", "closing", "101", "110", "2"),
                ("adit", "adit", "closing", "282", "112", "62"),
                ("wc", "working_capital", "closing", "154", "110", "35"),
                ("ra", "regulatory_assets", "closing", "182", "111", "72"),
                ("rl", "regulatory_liabilities", "closing", "254", "113", "60"),
                ("ws", "worksheet:adj501g", "closing", "501", "501", "1"),
            ]
            concept_contract = _h("w23-concept-contract")
            member_specs = []
            for cid, fid, act_s, src, vals in ror_members_data:
                ingest_f_act(act_s, cid, fid, y25_s, y26_s, pub_25, src)
                cells_spec = []
                for cell_id, term, pos, acct, pg, ln in cell_defs:
                    period_obj = {"start": y25_s, "end": y26_s} if pos == "annual" else {"instant": y26_s}
                    cell_obj = {"respondent": cid, "form": "2", "period": period_obj, "locator": {"type": "page_line", "page": pg, "line": ln, "column": "end"}}
                    ingest_w("admitted_filing_fact", f"{fid}-{cell_id}", {
                        "world": WORLD, "key": {"cell": cell_obj, "vintage": "originally_filed"},
                        "filing_id": fid, "filing_act_ref": act_s,
                        "value": {"type": "money", "ccy": "USD", "minor": str(vals[cell_id])},
                        "publication_time": {"at": pub_25}, "raw_token": str(vals[cell_id]), "source_sha256": src,
                        "extraction": {"parser": "xbrl", "parser_version": "v1"},
                        "rights": [{"source": src, "terms": terms_dig}],
                        "source_restrictions": {"rights": [{"source": src, "terms": terms_dig}]},
                        "admission_restrictions": {"rights": [{"source": src, "terms": terms_dig}]},
                        "available_to_decider": {"at": pub_25},
                    })
                    b_dig = _ror_cell_binding_digest(
                        cell_id, term, pos, acct, cid,
                        "duration" if pos == "annual" else "instant",
                        y25_s if pos == "annual" else y26_s,
                        y26_s if pos == "annual" else None,
                        pg, ln, "end", "xbrl", "v1", [src],
                    )
                    cells_spec.append({
                        "id": cell_id, "term": term, "position": pos, "part_201_account": acct,
                        "cell": cell_obj, "extraction": {"parser": "xbrl", "parser_version": "v1"},
                        "source_sha256s": [src],
                        "concept_receipt": {"concept_contract": concept_contract, "binding_digest": b_dig, "independent_check_sha256": src_check},
                    })
                member_specs.append({"respondent": cid, "cells": cells_spec})

            def mk_ror_card(cname: str, rb: dict[str, Any], ws: str | None = None) -> dict[str, Any]:
                card: dict[str, Any] = {
                    "construction": cname, "method": f"meth-{cname}", "metric": "return_on_rate_base",
                    "base_timing": "ending", "tax_regime": "corporate",
                    "noi_definition": "noi-v1", "capital_structure_basis": "total-capital", "debt_cost_basis": "embedded",
                    "effective": {"start": y25_s, "end": y26_s},
                    "rate_base": rb, "operating_income": {"operating_income": 1},
                    "source_sha256": src_card,
                    "admission_restrictions": {"rights": [{"source": src_card, "terms": terms_dig}]},
                    "available_to_decider": {"at": pub_25},
                }
                if ws is not None:
                    card["worksheet_501g"] = ws
                return card

            ror_cards = [
                mk_ror_card("C1", {"net_utility_plant": 1, "adit": -1}),
                mk_ror_card("C2", {"net_utility_plant": 1, "adit": -1, "working_capital": 1, "regulatory_assets": 1, "regulatory_liabilities": -1}),
                mk_ror_card("C3", {"net_utility_plant": 1, "adit": -1, "worksheet:adj501g": 1}, ws="ws-501g-v1"),
            ]
            ror_adm_rights = [{"source": s, "terms": terms_dig} for s in [src_f2_a, src_f2_b, src_f2_c, src_check, src_card]]
            ingest_w("admitted_ror_population", "ror-pop-rankable", {
                "id": "ror-pop-rankable", "recipe_digest": _h("ror-recipe-1"),
                "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                "vintage_policy": {"type": "latest_as_known_at", "at": cut_ts}, "calendar_year": 2025,
                "reporting_utc_offset_seconds": 0, "cards": ror_cards, "members": member_specs,
                "admission_restrictions": {"rights": ror_adm_rights}, "available_to_decider": {"at": pub_25},
            })
            # Single-eligible population => its own interval trivially spans the 1-member median => --rank MUST refuse 271!
            ingest_w("admitted_ror_population", "ror-pop-span-med", {
                "id": "ror-pop-span-med", "recipe_digest": _h("ror-recipe-2"),
                "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                "vintage_policy": {"type": "latest_as_known_at", "at": cut_ts}, "calendar_year": 2025,
                "reporting_utc_offset_seconds": 0, "cards": ror_cards, "members": [member_specs[0]],
                "admission_restrictions": {"rights": [{"source": s, "terms": terms_dig} for s in [src_f2_a, src_check, src_card]]},
                "available_to_decider": {"at": pub_25},
            })
            emit_step("bd085.ingest_ror_witnesses", (time.monotonic() - t0) * 1000.0, True, "accepted")

            # Live BD-085 screen WITH --rank succeeding across real admitted population!
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "ror_interval", "--mapping-id", "ror-pop-rankable", "--policy-id", "pol-w23", "--cut-unix-secs", str(cut_ts), "--rank", "--disclosure-use-file", str(use_ror_f)],
                "ratebase.screen",
                {"recipe": "ror_interval", "mapping_id": "ror-pop-rankable", "policy_id": "pol-w23", "cut_unix_secs": cut_ts, "rank": True, "disclosure_use": use_ror},
                None,
            )
            d = env.get("data", {})
            rows_by_resp = {r["respondent"]: r for r in d.get("rows", [])}
            ok = (
                ex == 0
                and d.get("engine") == "fpline-regscreen::ror_interval::screen"
                and d.get("declared_population") == 3
                and d.get("eligible_population") == 2
                and d.get("excluded_population") == 1
                and d.get("unavailable_population") == 0
                and rows_by_resp.get("C002001", {}).get("rank", {}).get("C1", {}).get("best_position") == 1
                and rows_by_resp.get("C002002", {}).get("rank", {}).get("C1", {}).get("best_position") == 2
                and rows_by_resp.get("C002003", {}).get("eligibility") == "ExcludedC1AtOrBelowFloor"
            )
            emit_step("bd085.ror_interval_live_ranked", ms, ok, "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            # Negative: interval spanning median MUST refuse 271 WITH computed data attached!
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "ror_interval", "--mapping-id", "ror-pop-span-med", "--policy-id", "pol-w23", "--cut-unix-secs", str(cut_ts), "--rank", "--disclosure-use-file", str(use_ror_f)],
                "ratebase.screen",
                {"recipe": "ror_interval", "mapping_id": "ror-pop-span-med", "policy_id": "pol-w23", "cut_unix_secs": cut_ts, "rank": True, "disclosure_use": use_ror},
                None,
            )
            ok = (
                ex == 3
                and env.get("refusal", {}).get("code") == "FPLINE-REF-271"
                and env.get("data", {}).get("engine") == "fpline-regscreen::ror_interval::screen"
                and env.get("data", {}).get("eligible_population") == 1
            )
            emit_step("bd085.ror_rank_spans_median_refusal", ms, ok, "refused", None if ok else f"got rc={ex} env={env}", exec_r, {"code": "FPLINE-REF-271", "title": "RankRefused"})

            # Negative: earned_equity_return MUST refuse 103
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "ror_interval", "--metric", "earned_equity_return", "--mapping-id", "ror-pop-rankable", "--policy-id", "pol-w23", "--cut-unix-secs", str(cut_ts)],
                "ratebase.screen",
                {"recipe": "ror_interval", "metric": "earned_equity_return", "mapping_id": "ror-pop-rankable", "policy_id": "pol-w23", "cut_unix_secs": cut_ts},
                None,
            )
            ok = ex == 3 and env.get("refusal", {}).get("code") == "FPLINE-REF-103"
            emit_step("bd085.ror_metric_refusal", ms, ok, "refused", None if ok else f"got rc={ex} env={env}", exec_r, {"code": "FPLINE-REF-103", "title": "SupportMismatch"})

            # ---- Engine 4: BD-052 (fpline-harvest::ecollection RSS) ----
            rss1_xml = _rss_doc([("393407", "C000633", "Wed, 02 Dec 2026 17:54:36 -0500", "2026-12-02T17:54:36-05:00")])
            rss2_xml = _rss_doc([
                ("393408", "C000633", "Wed, 02 Dec 2026 18:05:00 -0500", "2026-12-02T18:05:00-05:00"),
                ("393407", "C000633", "Wed, 02 Dec 2026 17:54:36 -0500", "2026-12-02T17:54:36-05:00"),
            ])
            rss1_path = files_dir / "ecol_1.xml"
            rss2_path = files_dir / "ecol_2.xml"
            rss1_path.write_text(rss1_xml, encoding="utf-8")
            rss2_path.write_text(rss2_xml, encoding="utf-8")

            key_r1 = f"fpline1:{WORLD}:raw:w23:ecol1:NT:g0"
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["filing", "ingest", "--record-kind", "ecollection_rss", "--raw-rss-file", str(rss1_path), "--feed-scope", "current", "--retrieved-at-unix-secs", "1796252100"],
                "filing.ingest",
                {"record_kind": "ecollection_rss", "raw_rss": rss1_xml, "feed_scope": "current", "retrieved_at_unix_secs": 1796252100},
                key_r1,
            )
            ok = ex == 0 and env.get("data", {}).get("engine") == "fpline-harvest::ecollection::FeedSnapshot::parse" and env.get("data", {}).get("item_count") == 1
            anc_r1 = env.get("anchor", "")
            emit_step("bd052.ecollection_ingest_snap1", ms, ok and bool(anc_r1), "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            key_r2 = f"fpline1:{WORLD}:raw:w23:ecol2:NT:g0"
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["filing", "ingest", "--record-kind", "ecollection_rss", "--raw-rss-file", str(rss2_path), "--feed-scope", "current", "--retrieved-at-unix-secs", "1796252800"],
                "filing.ingest",
                {"record_kind": "ecollection_rss", "raw_rss": rss2_xml, "feed_scope": "current", "retrieved_at_unix_secs": 1796252800},
                key_r2,
            )
            ok = ex == 0 and env.get("data", {}).get("item_count") == 2 and env.get("data", {}).get("eligible_download_count") == 4
            anc_r2 = env.get("anchor", "")
            emit_step("bd052.ecollection_ingest_snap2", ms, ok and bool(anc_r2), "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            # Negative: SHA-256 mismatch refuses 247 before CAS write!
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["filing", "ingest", "--record-kind", "ecollection_rss", "--raw-rss-file", str(rss1_path), "--expected-sha256", "aa" * 32],
                "filing.ingest",
                {"record_kind": "ecollection_rss", "raw_rss": rss1_xml, "expected_sha256": "aa" * 32},
                f"fpline1:{WORLD}:raw:w23:ecolbad:NT:g0",
            )
            ok = ex == 3 and env.get("refusal", {}).get("code") == "FPLINE-REF-247"
            emit_step("bd052.ecollection_sha_mismatch_refusal", ms, ok, "refused", None if ok else f"got rc={ex} env={env}", exec_r, {"code": "FPLINE-REF-247", "title": "ReparseMismatch"})

            # Query live FeedHistory at cut B (both snaps, 1 continuous rollover transition, 0 gaps)
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "ecollection_feed", "--as-of", anc_r2, "--form-filter", "form6q", "--cid", "C000633", "--year", "2026", "--only-eligible-downloads"],
                "ratebase.screen",
                {"recipe": "ecollection_feed", "as_of": anc_r2, "form_filter": "form6q", "company_id": "C000633", "year": 2026, "only_eligible_downloads": True},
                None,
            )
            d = env.get("data", {})
            ok = (
                ex == 0
                and d.get("engine") == "fpline-harvest::ecollection::FeedHistory::project"
                and d.get("snapshot_count") == 2
                and d.get("total_submission_count") == 2
                and d.get("filtered_submission_count") == 2
                and d.get("transition_count") == 1
                and d.get("continuous_transition_count") == 1
                and d.get("coverage_gap_count") == 0
            )
            emit_step("bd052.ecollection_feed_history_cut_b", ms, ok, "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            # Query at earlier anchor cut A (proves strict cut isolation: only 1 snapshot & 1 submission visible!)
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "--recipe", "ecollection_feed", "--as-of", anc_r1],
                "ratebase.screen",
                {"recipe": "ecollection_feed", "as_of": anc_r1},
                None,
            )
            d = env.get("data", {})
            ok = ex == 0 and d.get("snapshot_count") == 1 and d.get("total_submission_count") == 1 and d.get("transition_count") == 0
            emit_step("bd052.ecollection_feed_cut_a_isolation", ms, ok, "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            # Final replay.verify over the entire committed ledger & CAS!
            ex, env, _, exec_r, ms = cli.invoke(cred_path, ["replay", "verify", anc_r2], "replay.verify", {"anchor": anc_r2}, None)
            ok = ex == 0 and env.get("data", {}).get("verified") is True
            emit_step("replay.verify_final", ms, ok, "accepted", None if ok else f"got rc={ex} env={env}", exec_r)

            # Exercise the retained excerpt and a generated stress window
            # under distinct capture keys.
            feed_cli = ["ratebase", "screen", "--recipe", "ecollection_feed"]
            feed_args = {"recipe": "ecollection_feed"}
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path, [*feed_cli, "--require-complete"], "ratebase.screen",
                {**feed_args, "require_complete": True}, None,
            )
            ok = ex == 3 and env.get("refusal", {}).get("code") == "FPLINE-REF-270"
            emit_step("bd052.rss_incomplete", ms, ok, "refused", None if ok else "unsupported cohort claim",
                      exec_r, {"code": "FPLINE-REF-270", "title": "FilingIncomplete"})
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path, [*feed_cli, "--limit", "1"], "ratebase.screen", {**feed_args, "limit": 1}, None,
            )
            first = env.get("data", {})
            cursor = first.get("next_cursor") or ""
            ok = (ex == 0 and first.get("cut_anchor_id") == anc_r2 and first.get("page_count") == 1
                  and first.get("filtered_submission_count") == 2 and bool(cursor)
                  and [r["filing_id"] for r in first.get("submissions", [])] == ["393407"])
            emit_step("bd052.page_first", ms, ok, "accepted", None if ok else "missing first page or cursor", exec_r)

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path, ["filing", "ingest", "--record-kind", "ecollection_rss", "--raw-rss-file", str(rss1_path)],
                "filing.ingest", {"record_kind": "ecollection_rss", "raw_rss": rss1_xml},
                f"fpline1:{WORLD}:raw:w23:notime:NT:g0",
            )
            ok = ex == 2 and env.get("refusal", {}).get("code") == "FPLINE-REF-201" and env.get("anchor") == anc_r2
            emit_step("bd052.require_capture_time", ms, ok, "refused", None if ok else "bad missing-time disposition",
                      exec_r, {"code": "FPLINE-REF-201", "title": "InvalidRss"})

            stage_dir = data_dir / "ops" / "ecollection"
            stage_dir.mkdir(mode=0o700, parents=True, exist_ok=True)

            def staged(digest: str, label: str, when: int, credential: Path = cred_path):
                return cli.invoke(
                    credential, ["filing", "ingest", "--record-kind", "ecollection_rss", "--staged-rss-sha256",
                                 digest, "--retrieved-at-unix-secs", str(when)],
                    "filing.ingest", {"record_kind": "ecollection_rss", "staged_rss_sha256": digest,
                                      "retrieved_at_unix_secs": when},
                    f"fpline1:{WORLD}:raw:w23:{label}:NT:g0",
                )

            excerpt_sha = hashlib.sha256(excerpt).hexdigest()
            stage_file = stage_dir / f"{excerpt_sha}.xml"
            stage_file.write_bytes(excerpt)
            bad_sha = "ab" * 32
            (stage_dir / f"{bad_sha}.xml").write_bytes(excerpt)
            ex, env, _, exec_r, ms = staged(bad_sha, "rsswrong", 1796253000)
            ok = ex == 3 and env.get("refusal", {}).get("code") == "FPLINE-REF-247" and env.get("anchor") == anc_r2
            emit_step("bd052.staged_content_mismatch", ms, ok, "refused", None if ok else "address mismatch",
                      exec_r, {"code": "FPLINE-REF-247", "title": "ReparseMismatch"})

            linked_sha = hashlib.sha256(rss1_path.read_bytes()).hexdigest()
            (stage_dir / f"{linked_sha}.xml").symlink_to(rss1_path)
            ex, env, _, exec_r, ms = staged(linked_sha, "rsslink", 1796253000)
            ok = ex == 2 and env.get("refusal", {}).get("code") == "FPLINE-REF-201" and env.get("anchor") == anc_r2
            emit_step("bd052.staged_symlink", ms, ok, "refused", None if ok else "expected symlink refusal",
                      exec_r, {"code": "FPLINE-REF-201", "title": "InvalidRss"})

            # Only the excerpt bytes are publisher material. All retrieval
            # instants in this suite belong to the synthetic replay timeline.
            ex, env, _, exec_r, ms = staged(excerpt_sha, "rssprefix", 1796253000)
            receipt = env.get("data", {})
            anc_r3 = env.get("anchor", "")
            ok = (ex == 0 and bool(anc_r3) and anc_r3 != anc_r2 and receipt.get("item_count") == 1
                  and receipt.get("source_sha256") == excerpt_sha and receipt.get("retrieved_at_unix_secs") == 1796253000)
            emit_step("bd052.retained_excerpt", ms, ok, "accepted", None if ok else "missing excerpt receipt", exec_r)

            # Replay must authorize the reader before comparing the key or looking at the stage.
            ex, env, _, exec_r, ms = staged(excerpt_sha, "rssprefix", 1796253000, owner_cred)
            ok = (ex == 7 and env.get("refusal", {}).get("code") == "FPLINE-REF-306"
                  and env.get("data") == {"untrusted": []})
            emit_step("bd052.staged_role", ms, ok, "refused", None if ok else "unauthorized ingest replay",
                      exec_r, {"code": "FPLINE-REF-306", "title": "RoleNotHeld"})
            stage_file.write_bytes(b"changed after commit")
            ex, env, _, exec_r, ms = staged(excerpt_sha, "rssprefix", 1796253000)
            ok = (ex == 0 and env.get("anchor") == anc_r3 and env.get("data", {}).get("already_prepared") is True
                  and {**json.loads(env["data"]["outcome_json"]), "untrusted": []} == receipt)
            emit_step("bd052.staged_replay", ms, ok, "accepted", None if ok else "replay did not retain receipt", exec_r)

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path, [*feed_cli, "--cursor", cursor], "ratebase.screen", {**feed_args, "cursor": cursor}, None,
            )
            page = env.get("data", {})
            ok = (ex == 0 and page.get("cut_anchor_id") == anc_r2 and page.get("snapshot_count") == 2
                  and page.get("fingerprint") == first.get("fingerprint") and page.get("next_cursor") is None
                  and [r["filing_id"] for r in page.get("submissions", [])] == ["393408"])
            emit_step("bd052.pinned_after_append", ms, ok, "accepted", None if ok else "unstable page", exec_r)

            for case, token, flags, kwargs in [
                ("filter", cursor, ["--cid", "C000633"], {"company_id": "C000633"}),
                ("anchor", cursor, ["--as-of", anc_r3], {"as_of": anc_r3}),
                ("tampered", cursor + "x", [], {}),
            ]:
                ex, env, _, exec_r, ms = cli.invoke(
                    cred_path, [*feed_cli, "--cursor", token, *flags], "ratebase.screen",
                    {**feed_args, "cursor": token, **kwargs}, None,
                )
                ok = (ex == 7 and env.get("refusal", {}).get("code") == "FPLINE-REF-305"
                      and env.get("data") == {"untrusted": []})
                emit_step(f"bd052.cursor_{case}", ms, ok, "refused", None if ok else "cursor escaped its scope",
                          exec_r, {"code": "FPLINE-REF-305", "title": "WorldMismatch"})

            ex, env, _, exec_r, ms = cli.invoke(cred_path, feed_cli, "ratebase.screen", feed_args, None)
            rows = env.get("data", {}).get("submissions", [])
            row = next((x for x in rows if x["filing_id"] == "393407"), {})
            docs = row.get("documents", [])
            ok = (ex == 0 and row.get("source_sha256") == excerpt_sha
                  and row.get("source_cas_root") == receipt.get("cas_root") and row.get("source_record") == 1
                  and row.get("source_class") == "unknown" and env["data"].get("legacy_capture_count") == 0
                  and row.get("published_unix_secs") == 1796252076 and row.get("first_seen_unix_secs") == 1796252100
                  and row.get("last_seen_unix_secs") == 1796253000 and row.get("source_retrieved_at_unix_secs") == 1796253000
                  and len(docs) == 2 and {d["kind"] for d in docs} == {"HTML_RENDERING", "XBRL_INSTANCE_FILE"}
                  and all(d["url"].encode() in excerpt[d["byte_start"]:d["byte_end"]] for d in docs)
                  and any("/497388/1?filename=393407-" in d["url"] for d in docs))
            emit_step("bd052.official_descriptors", ms, ok, "accepted", None if ok else "bad excerpt locators", exec_r)

            # A generated, explicitly non-golden window larger than the wire
            # frame. Walk it to exhaustion, checking every ID and counting once.
            large_sha = hashlib.sha256(large).hexdigest()
            (stage_dir / f"{large_sha}.xml").write_bytes(large)
            ex, env, _, exec_r, ms = staged(large_sha, "rssbulk", 1796254000)
            anc_r4 = env.get("anchor", "")
            receipt = env.get("data", {})
            ok = (len(large) > 1024 * 1024 and ex == 0 and bool(anc_r4) and anc_r4 != anc_r3
                  and receipt.get("source_sha256") == large_sha and receipt.get("item_count") == 650
                  and receipt.get("gap_count") == 0 and receipt.get("eligible_download_count") == 1300)
            emit_step("bd052.generated_window", ms, ok, "accepted", None if ok else "bad large-window receipt", exec_r)

            collected: list[str] = []
            token = None
            for index in range(7):
                page_flags = ["--cursor", token] if token else []
                page_args = {"cursor": token} if token else {}
                ex, env, raw, exec_r, ms = cli.invoke(
                    cred_path, [*feed_cli, "--cid", "C000999", "--limit", "100", *page_flags], "ratebase.screen",
                    {**feed_args, "company_id": "C000999", "limit": 100, **page_args}, None,
                )
                data = env.get("data", {})
                page_rows = data.get("submissions", [])
                token = data.get("next_cursor")
                collected.extend(row["filing_id"] for row in page_rows)
                ok = (ex == 0 and len(raw) <= 1024 * 1024 and data.get("cut_anchor_id") == anc_r4
                      and data.get("total_submission_count") == 652 and data.get("filtered_submission_count") == 650
                      and data.get("snapshot_count") == 4 and data.get("form_counts") == {"FORM-6Q": 652}
                      and data.get("complete_cohort") is False and data.get("coverage_gap_count", 0) > 0
                      and any(g.get("reason") == "discontinuity" and g.get("before_sha256") == excerpt_sha
                              and g.get("after_sha256") == large_sha for g in data.get("coverage_gaps", []))
                      and data.get("page_count") == len(page_rows) == (100 if index < 6 else 50)
                      and all(row["source_sha256"] == large_sha and len(row["documents"]) == 2 for row in page_rows)
                      and bool(token) == (index < 6)
                      and collected == [str(600000 + j) for j in range(len(collected))])
                emit_step(f"bd052.generated_page_{index + 1}", ms, ok, "accepted",
                          None if ok else f"wrong inventory after {len(collected)} filings", exec_r)
                if not token:
                    break

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path, [*feed_cli, "--cut-unix-secs", "1796252800"], "ratebase.screen",
                {**feed_args, "cut_unix_secs": "1796252800"}, None,
            )
            data = env.get("data", {})
            ok = (ex == 0 and data.get("cut_anchor_id") == anc_r4 and data.get("cut_unix_secs") == 1796252800
                  and data.get("snapshot_count") == 2 and data.get("inventory_digest") == first.get("inventory_digest")
                  and data.get("filtered_submission_count") == 2)
            emit_step("bd052.retrieval_cut", ms, ok, "accepted", None if ok else "future capture leaked", exec_r)

            ex, env, _, exec_r, ms = cli.invoke(cred_path, ["replay", "verify", anc_r4], "replay.verify", {"anchor": anc_r4}, None)
            ok = ex == 0 and env.get("data", {}).get("verified") is True
            emit_step("bd052.staged_verify", ms, ok, "accepted", None if ok else "staged CAS replay failed", exec_r)
        finally:
            if proc is not None:
                km._stop_daemon(proc)

    rcpt = writer.finish_and_write(str(out_log))
    raw_log = out_log.read_bytes()
    expected_bins = {"fplined": fplined_dig}
    if fpline_dig is not None:
        expected_bins["fpline"] = fpline_dig
    log_dig, trace_dig = tl.validate_log_bytes(
        raw_log,
        expected_bead="BD-074",
        expected_bin_digests=expected_bins,
        log_path=str(out_log),
    )
    return {
        "bead": "BD-074",
        "covers": ["BD-074", "BD-078", "BD-085", "BD-052"],
        "verdict": rcpt["verdict"],
        "steps_total": rcpt["steps_total"],
        "steps_pass": rcpt["steps_pass"],
        "steps_fail": rcpt["steps_fail"],
        "client_transport": "fpline-cli" if fpline_bin else "unix-socket",
        "log_path": str(out_log),
        "log_digest": log_dig,
        "trace_digest": trace_dig,
    }


def main(argv: list[str]) -> int:
    if len(argv) < 4:
        sys.stderr.write("usage: bd074_078_085_052_live_engines.py <repo_root> <out_log> <fplined_bin> [fpline_bin]\n")
        return 2
    repo_root = Path(argv[1]).resolve()
    out_log = Path(argv[2])
    fplined_bin = argv[3]
    fpline_bin = argv[4] if len(argv) > 4 else ""
    try:
        summary = _run_suite(repo_root, out_log, fplined_bin, fpline_bin)
    except Exception as exc:
        sys.stderr.write(f"bd074_078_085_052_live_engines: {exc}\n")
        return 1
    print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
    if summary["verdict"] != "PASS":
        for line in out_log.read_text(encoding="utf-8", errors="replace").splitlines():
            if '"verdict":"FAIL"' in line or '"verdict": "FAIL"' in line:
                sys.stderr.write(f"FAIL_STEP: {line}\n")
    return 0 if summary["verdict"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
