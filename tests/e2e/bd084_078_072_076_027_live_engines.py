"""Real-binary two-process E2E harness for Wave-24 wired domain engines:
  1. BD-084 + BD-057: `fpline-regscreen::cross_schedule_fuel` + `filing_quarters`
     (Page 520 vs Page 508 explained_subtotal, 4 direct Form 2/3Q quarters, Page 518
     peak-day 365-day diagnostic, and `104 NonIdentifiable` refusal on `meter_bias`).
  2. BD-078 + BD-410: `fpline-regscreen::multiplier::reconstruct` + `notice_source::assess_notice`
     (matched 6-decimal oil-index multiplier bound to operative `CELL-FIL` `LegalFact`
     status witness + `PublishedMismatch` diagnostic refusal).
  3. BD-072: `fpline-crosswalk::history::CrosswalkHistory` (`alignment xwalk get`,
     `explain`, `join` with `Supersede` lifecycle, statistical `210 CrosswalkBelowFloor`,
     and conflicting `248 ConflictedLinkJoin`).
  4. BD-076: `fpline-ratebase::workpaper::Workpaper::project` (`workpaper_kahn` screen).
  5. BD-027: `anchor.diff` composable log-suffix verification + `--subject` filter,
     daemon restart replay determinism, and final `replay.verify`.
"""

from __future__ import annotations

import hashlib
import json
import math
import os
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
PRINCIPAL = "operator-local"
DAY = 86_400
FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd084.078.072.076.027.live_engines_fault_lib.v1")


def _b3_hex(data: bytes) -> str:
    return tl.blake3_bytes(data).split(":", 1)[1]


def _h(label: str) -> str:
    return _b3_hex(label.encode("utf-8"))


def _sha(label: str) -> str:
    return hashlib.sha256(label.encode("utf-8")).hexdigest()


def _unix(y: int, m: int, d: int) -> int:
    return int(datetime(y, m, d, 0, 0, 0, tzinfo=timezone.utc).timestamp())


def _short_tmp_parent() -> str | None:
    cur = os.environ.get("TMPDIR", "/tmp")
    return "/tmp" if len(cur) > 70 else None


def _dth_basis(src_dig: str) -> dict[str, Any]:
    return {
        "id": "BTU-IT",
        "unit": "Dth",
        "definition": "energy",
        "btu": "it",
        "joules_num": 52752792631,
        "joules_den": 50000000,
        "source_ref": "NIST-IT-BTU",
        "source_digest": src_dig,
    }


def _bm_basis(src_dig: str) -> dict[str, Any]:
    return {
        "id": "BASE-LIQ-60F-BM",
        "unit": "bbl-mi",
        "definition": "volume_distance",
        "liq_basis": "gsv_60f",
        "source_ref": "API-MPMS-60F",
        "source_digest": src_dig,
    }


def _rights_list(shas: list[str], terms: str) -> list[dict[str, str]]:
    seen: list[str] = []
    for s in shas:
        if s not in seen:
            seen.append(s)
    return [{"source": s, "terms": terms} for s in seen]


def _source_pin(
    rcpt: str,
    sha: str,
    locator: str,
    vintage: str,
    pub_u: int,
    avail_u: int,
    terms: str,
) -> dict[str, Any]:
    return {
        "world": WORLD,
        "receipt": rcpt,
        "source_sha256": sha,
        "locator": locator,
        "vintage": vintage,
        "publication_time": {"at": pub_u},
        "available_to_decider": {"at": avail_u},
        "admission_restrictions": {"label": [], "rights": _rights_list([sha], terms)},
    }


def _run_suite(repo_root: Path, out_log: Path, fplined_bin: str, fpline_bin: str) -> dict[str, Any]:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries" / "gates.toml"))
    script_path = repo_root / "tests" / "e2e" / "bd084_078_072_076_027_live_engines"
    py_dig = tl.blake3_file(os.path.abspath(__file__))
    git_label, commit_dig = tl.commit_digest(str(repo_root), [lock_dig, reg_dig, fplined_dig, py_dig])

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": py_dig,
        "mutation_library": FAULT_LIB_DIGEST,
        "registry": reg_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-084",
        repo_root=str(repo_root),
        script_path=str(script_path),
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
        reason = None if cond else (why or f"{step_id} failed")[:500]
        if not cond:
            sys.stderr.write(f"FAIL {step_id}: {reason}\n")
        writer.emit(
            step=step_id,
            inputs={},
            expected={"t": "bool", "v": True, "src": "spec:BD-084"},
            observed={"t": "bool", "v": cond},
            cmp_op="eq",
            verdict="PASS" if cond else "FAIL",
            decision=decision,
            reason=reason,
            refusal=refusal,
            fault=None,
            exec_rec=exec_rec,
            elapsed_ms=elapsed_ms,
        )

    with tempfile.TemporaryDirectory(prefix="fpl_w24_", dir=_short_tmp_parent()) as td:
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
                    "sources": _rights_list(sources, terms),
                }
                return obj, wfile(f"use_{venue_name}", obj)

            def ingest_w(kind: str, subj: str, payload: dict[str, Any]) -> dict[str, Any]:
                pf = wfile(f"w_{subj}", payload)
                key = f"fpline1:{WORLD}:raw:w24:{subj}:NT:g0"
                ex, env, _, _, _ = cli.invoke(
                    cred_path,
                    ["filing", "ingest", "--record-kind", kind, "--subject", subj, "--payload-file", str(pf)],
                    "filing.ingest",
                    {"record_kind": kind, "subject": subj, "payload": payload},
                    key,
                )
                if ex != 0 or env.get("event") != "result":
                    raise RuntimeError(f"ingest {kind}/{subj} failed rc={ex}: {env}")
                return env

            # ------------------------------------------------------------------
            # Shared digests, dates, and disclosure policy
            # ------------------------------------------------------------------
            terms_dig = _h("w24.terms.public")
            obs_pol = _h("w24.obs.policy")
            basis_dth_src = _h("w24.basis.dth")
            basis_bm_src = _h("w24.basis.bm")
            fuel_map_sha = _sha("w24.fuel.map")
            fuel_tol_sha = _sha("w24.fuel.tol")
            fuel_ann_sha = _sha("w24.fuel.annual")
            fuel_q_sha = _sha("w24.fuel.qtr")
            fuel_sub_sha = _sha("w24.fuel.subtotal.cite")
            notice_sha = _sha("w24.notice.pdf")
            notice_text_sha = _sha("w24.notice.clause.text")
            sel_sha = _sha("w24.notice.sel")
            adj_sha = _sha("w24.notice.adj")
            rnd_sha = _sha("w24.notice.rnd")
            ann_fig_sha = _sha("w24.notice.ann_fig")
            ppi_prior_sha = _sha("w24.bls.ppi.2024")
            ppi_recent_sha = _sha("w24.bls.ppi.2025")
            xw_dbf_sha = _sha("w24.xw.dbf.raw")
            xw_dbf_cnt = _h("w24.xw.dbf.content")
            xw_dbf_sch = _sha("w24.xw.dbf.schema")
            xw_mod_sha = _sha("w24.xw.model.raw")
            xw_mod_cnt = _h("w24.xw.model.content")
            xw_mod_sch = _sha("w24.xw.model.schema")
            xw_reg_sha = _sha("w24.xw.reg.raw")
            xw_reg_cnt = _h("w24.xw.reg.content")
            xw_reg_sch = _sha("w24.xw.reg.schema")
            wp_book_sha = _sha("w24.wp.xlsx")
            wp_map_dig = _h("w24.wp.map")
            wp_excl_dig = _h("w24.wp.excl")

            fuel_sources = [fuel_map_sha, fuel_tol_sha, fuel_ann_sha, fuel_q_sha, fuel_sub_sha]
            notice_sources = [notice_sha, sel_sha, adj_sha, rnd_sha, ann_fig_sha, ppi_prior_sha, ppi_recent_sha]
            xw_sources = [
                xw_dbf_sha, xw_dbf_cnt, xw_dbf_sch,
                xw_mod_sha, xw_mod_cnt, xw_mod_sch,
                xw_reg_sha, xw_reg_cnt, xw_reg_sch,
            ]
            wp_sources = [wp_book_sha, wp_map_dig, basis_bm_src, wp_excl_dig]
            all_sources = [*fuel_sources, *notice_sources, *xw_sources, *wp_sources, basis_dth_src]

            cut_unix = _unix(2026, 8, 1)
            venues_all = [
                {"type": "internal", "name": "internal-cross-schedule-fuel"},
                {"type": "internal", "name": "internal-multiplier-notice"},
                {"type": "internal", "name": "internal-crosswalk"},
                {"type": "internal", "name": "internal-workpaper-kahn"},
            ]

            pol_env = ingest_w("admitted_disclosure_policy", "pol-w24", {
                "epoch": 1,
                "worlds": [{"world": WORLD, "label": []}],
                "entitlements": [{
                    "id": "ent-w24-op",
                    "principal": PRINCIPAL,
                    "world": WORLD,
                    "compartments": ["internal"],
                    "purposes": ["analysis"],
                    "access": "content",
                    "validity": {"start": 0, "end": 4_000_000_000},
                }],
                "rights": [
                    {
                        "id": f"rg-w24-{idx}",
                        "source": src,
                        "terms": terms_dig,
                        "world": WORLD,
                        "recipients": [PRINCIPAL],
                        "purposes": ["analysis"],
                        "venues": venues_all,
                        "forms": ["typed_value", "free_text"],
                        "validity": {"start": 0, "end": 4_000_000_000},
                    }
                    for idx, src in enumerate(all_sources)
                ],
            })
            anc_early = pol_env["anchor"]

            use_fuel, use_fuel_f = make_use("internal-cross-schedule-fuel", fuel_sources, terms_dig)
            use_mn, use_mn_f = make_use("internal-multiplier-notice", notice_sources, terms_dig)
            use_xw, use_xw_f = make_use("internal-crosswalk", xw_sources, terms_dig)
            use_wp, use_wp_f = make_use("internal-workpaper-kahn", wp_sources, terms_dig)

            # ------------------------------------------------------------------
            # 1. BD-084 + BD-057: cross_schedule_fuel + filing_quarters
            # ------------------------------------------------------------------
            t0 = time.monotonic()
            fy24_start = _unix(2024, 1, 1)
            fy24_end = _unix(2025, 1, 1)
            q_starts = [
                (_unix(2024, 1, 1), _unix(2024, 4, 1)),
                (_unix(2024, 4, 1), _unix(2024, 7, 1)),
                (_unix(2024, 7, 1), _unix(2024, 10, 1)),
                (_unix(2024, 10, 1), _unix(2025, 1, 1)),
            ]
            pub_24 = _unix(2025, 4, 15)
            avail_24 = _unix(2025, 5, 1)
            ext_f2 = {"parser": "xbrl", "parser_version": "v1"}
            dth_basis = _dth_basis(basis_dth_src)

            def ingest_f_act(subj: str, cid: str, fid: str, p_s: int, p_e: int, pub: int, src: str) -> None:
                ingest_w("admitted_legal_fact", subj, {
                    "kind": "filing_act",
                    "issuer": {"type": "transporter", "id": cid},
                    "instrument": {"identity": fid, "version": "original", "locator": f"filing/{fid}"},
                    "act": {"actor": "filer", "role": "officer", "world": WORLD, "at": pub, "receipt": _h(subj), "origin": "ingested"},
                    "payload": {"type": "clause", "locator": f"filing/{fid}/cover", "text_sha256": src},
                    "time": {
                        "act_time": {"at": pub},
                        "effective": {"start": p_s, "end": p_e},
                        "publication_time": {"at": pub},
                        "record_time": {"source": "filing", "observed_at": pub, "offset_bound": 0},
                    },
                    "status": "filed",
                    "jurisdiction": "nga4",
                    "provenance": {"sources": [src]},
                    "input_restrictions": [{"kind": "source", "id": src, "label": [], "rights": _rights_list([src], terms_dig)}],
                    "confidentiality": [],
                    "rights": _rights_list([src], terms_dig),
                    "available_to_decider": {"at": pub},
                })

            ingest_f_act("act-f2-2024", "C000640", "fil-f2-2024", fy24_start, fy24_end, pub_24, fuel_ann_sha)
            ingest_f_act("act-3q-2024", "C000640", "fil-3q-2024", fy24_start, fy24_end, pub_24, fuel_q_sha)

            def ingest_dth_fact(
                subj: str,
                form: str,
                fid: str,
                act_ref: str,
                p_start: int,
                p_end: int,
                page: str,
                line: str,
                dth_val: int,
                src_sha: str,
            ) -> dict[str, Any]:
                cell = {
                    "respondent": {"cid": "C000640"},
                    "form": form,
                    "period": {"start": p_start, "end": p_end},
                    "locator": {"type": "page_line", "page": page, "line": line, "column": "b"},
                }
                binding = {
                    "cell": cell,
                    "extraction": ext_f2,
                    "source_sha256s": [src_sha],
                    "read_mode": "operational",
                }
                ingest_w("admitted_filing_fact", subj, {
                    "scope_tag": "fuel24",
                    "world": WORLD,
                    "key": {"cell": cell, "vintage": "originally_filed"},
                    "filing_id": fid,
                    "filing_act_ref": act_ref,
                    "value": {
                        "type": "quantity",
                        "kind": "energy",
                        "mantissa": str(dth_val),
                        "scale": 0,
                        "basis": dth_basis,
                    },
                    "publication_time": {"at": pub_24},
                    "raw_token": str(dth_val),
                    "source_sha256": src_sha,
                    "extraction": ext_f2,
                    "confidentiality": [],
                    "rights": _rights_list([src_sha], terms_dig),
                    "source_restrictions": {"label": [], "rights": _rights_list([src_sha], terms_dig)},
                    "admission_restrictions": {"label": [], "rights": _rights_list([src_sha], terms_dig)},
                    "available_to_decider": {"at": avail_24},
                })
                return binding

            # Annual Form 2 cells (Page 520 line 10 fuel, Page 508 stations + subtotal, Page 520 line 30 deliveries, Page 518 peak day)
            b_p520_fuel = ingest_dth_fact("ff-p520-fuel", "2", "fil-f2-2024", "act-f2-2024", fy24_start, fy24_end, "520", "10", 1000, fuel_ann_sha)
            b_st1 = ingest_dth_fact("ff-p508-st1", "2", "fil-f2-2024", "act-f2-2024", fy24_start, fy24_end, "508", "1", 600, fuel_ann_sha)
            b_st2 = ingest_dth_fact("ff-p508-st2", "2", "fil-f2-2024", "act-f2-2024", fy24_start, fy24_end, "508", "2", 400, fuel_ann_sha)
            b_st_tot = ingest_dth_fact("ff-p508-tot", "2", "fil-f2-2024", "act-f2-2024", fy24_start, fy24_end, "508", "99", 1000, fuel_ann_sha)
            b_p520_del = ingest_dth_fact("ff-p520-del", "2", "fil-f2-2024", "act-f2-2024", fy24_start, fy24_end, "520", "30", 365000, fuel_ann_sha)
            b_p518_pk = ingest_dth_fact("ff-p518-pk", "2", "fil-f2-2024", "act-f2-2024", fy24_start, fy24_end, "518", "1", 1500, fuel_ann_sha)

            # Direct quarters: Q1-Q3 from Form 3Q, Q4 direct from annual Form 2 (per BD-057/BD-084 rules)
            q_reqs = []
            for qi, (qs, qe) in enumerate(q_starts, start=1):
                if qi < 4:
                    qb = ingest_dth_fact(f"ff-3q-q{qi}", "3Q", "fil-3q-2024", "act-3q-2024", qs, qe, "520", "10", 250, fuel_q_sha)
                    q_src = fuel_q_sha
                else:
                    qb = ingest_dth_fact("ff-f2-q4", "2", "fil-f2-2024", "act-f2-2024", qs, qe, "520", "10", 250, fuel_ann_sha)
                    q_src = fuel_ann_sha
                q_reqs.append({
                    "mapping_source": fuel_map_sha,
                    "respondent": {"cid": "C000640"},
                    "coordinate": {"type": "page_line", "page": "520", "line": "10", "column": "b"},
                    "quarter": qi,
                    "inputs": {"type": "direct", "source": qb},
                    "available_to_decider": {"at": avail_24},
                    "admission_restrictions": {"label": [], "rights": _rights_list([fuel_map_sha, q_src], terms_dig)},
                })

            ingest_w("admitted_cross_schedule_fuel", "csf-w24", {
                "id": "csf-w24-2024",
                "mapping_source": fuel_map_sha,
                "tolerance_source": fuel_tol_sha,
                "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                "scope_tag": "fuel24",
                "vintage_policy": {"type": "latest_as_known_at", "at": cut_unix},
                "reporting_utc_offset_seconds": 0,
                "energy_basis": dth_basis,
                "cases": [{
                    "cid": "C000640",
                    "year": 2024,
                    "system": "mainline",
                    "system_scope": {"type": "legacy_page_lines"},
                    "family": "gas_form2",
                    "vintage": "originally_filed",
                    "annual_filing_id": "fil-f2-2024",
                    "annual_source": fuel_ann_sha,
                    "station_fuel": {
                        "page520_fuel": b_p520_fuel,
                        "stations": [
                            {"id": "st1", "role": "fuel", "source": b_st1},
                            {"id": "st2", "role": "fuel", "source": b_st2},
                            {
                                "id": "st_total",
                                "role": "declared_subtotal",
                                "citation_source": fuel_sub_sha,
                                "citation_locator": "p508:L99",
                                "source": b_st_tot,
                            },
                        ],
                    },
                    "annual_quarters": [{
                        "id": "aq-fuel",
                        "line": "fuel",
                        "annual": b_p520_fuel,
                        "quarters": q_reqs,
                    }],
                    "peak_day": {
                        "page520_deliveries_including_fuel": b_p520_del,
                        "page518_reported_peak_day": b_p518_pk,
                    },
                }],
                "available_to_decider": {"at": avail_24},
                "admission_restrictions": {"label": [], "rights": _rights_list(fuel_sources, terms_dig)},
            })
            emit_step("bd084.ingest_cross_schedule_witnesses", (time.monotonic() - t0) * 1000.0, True, "accepted")

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "ratebase", "screen", "--recipe", "cross_schedule_fuel",
                    "--mapping-id", "csf-w24", "--policy-id", "pol-w24",
                    "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_fuel_f),
                ],
                "ratebase.screen",
                {
                    "recipe": "cross_schedule_fuel", "mapping_id": "csf-w24", "policy_id": "pol-w24",
                    "cut_unix_secs": cut_unix, "disclosure_use": use_fuel,
                },
                None,
            )
            c0 = ((env.get("data") or {}).get("cases") or [{}])[0]
            sf = c0.get("station_fuel") or {}
            aq0 = (c0.get("annual_quarters") or [{}])[0]
            pd = c0.get("peak_day") or {}
            fuel_ok = (
                ex == 0
                and env.get("event") == "result"
                and sf.get("class") == "explained_subtotal"
                and sf.get("adjusted_station_sum") == "1000"
                and sf.get("adjusted_delta") == "0"
                and sf.get("excluded_subtotal") == "st_total"
                and aq0.get("class") == "consistent"
                and aq0.get("quarter_sum") == "1000"
                and aq0.get("quarters_ok") == 4
                and pd.get("divisor_days") == 365
                and pd.get("average_daily_deliveries") == "1000"
                and pd.get("capacity") == "unsupported_reported_numbers_only"
            )
            emit_step(
                "bd084.cross_schedule_fuel_and_quarters",
                ms,
                fuel_ok,
                "accepted",
                None if fuel_ok else f"unexpected fuel reply rc={ex}: {env}",
                exec_r,
            )

            # BD-084 negative: meter_bias -> 104 NonIdentifiable
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "ratebase", "screen", "--recipe", "cross_schedule_fuel",
                    "--mapping-id", "csf-w24", "--policy-id", "pol-w24",
                    "--cut-unix-secs", str(cut_unix), "--screen-purpose", "meter_bias",
                    "--disclosure-use-file", str(use_fuel_f),
                ],
                "ratebase.screen",
                {
                    "recipe": "cross_schedule_fuel", "mapping_id": "csf-w24", "policy_id": "pol-w24",
                    "cut_unix_secs": cut_unix, "screen_purpose": "meter_bias", "disclosure_use": use_fuel,
                },
                None,
            )
            nb_ok = ex != 0 and (env.get("refusal") or {}).get("code") == "FPLINE-REF-104"
            emit_step(
                "bd084.meter_bias_non_identifiable_104",
                ms,
                nb_ok,
                "refused",
                None if nb_ok else f"expected 104 NonIdentifiable, got rc={ex}: {env}",
                exec_r,
                {"code": "FPLINE-REF-104", "title": "NonIdentifiable"},
            )

            # ------------------------------------------------------------------
            # 2. BD-078 + BD-410: multiplier::reconstruct + notice_source::assess_notice
            # ------------------------------------------------------------------
            t0 = time.monotonic()
            notice_pub_u = _unix(2026, 5, 19)
            notice_avail_u = _unix(2026, 5, 20)
            idx_start = _unix(2026, 7, 1)
            idx_end = _unix(2027, 7, 1)

            ingest_w("admitted_legal_act", "act-notice-2026", {
                "actor": "ferc-secretary",
                "role": "issuer",
                "world": WORLD,
                "at": notice_pub_u,
                "receipt": _h("act-notice-2026"),
                "origin": "ingested",
            })
            lf_notice_env = ingest_w("admitted_legal_fact", "lf-notice-2026", {
                "kind": "notice",
                "issuer": "ferc",
                "instrument": {
                    "identity": "20260519-3001",
                    "version": "v2026-05",
                    "locator": "FR-2026-09998:p1",
                },
                "legal_act_id": "act-notice-2026",
                "payload": {
                    "type": "clause",
                    "locator": "FR-2026-09998:p1",
                    "text_sha256": notice_text_sha,
                },
                "time": {
                    "act_time": {"at": notice_pub_u},
                    "effective": {"start": idx_start, "end": idx_end},
                    "publication_time": {"at": notice_pub_u},
                    "record_time": {"source": "filing", "observed_at": notice_pub_u, "offset_bound": 0},
                },
                "status": "final",
                "jurisdiction": "ica",
                "provenance": {"sources": [notice_sha]},
                "input_restrictions": [{"kind": "source", "id": notice_sha, "label": [], "rights": _rights_list([notice_sha], terms_dig)}],
                "confidentiality": [],
                "rights": _rights_list([notice_sha], terms_dig),
                "available_to_decider": {"at": notice_avail_u},
            })
            notice_status_witness = lf_notice_env["data"]["cas_root"]
            anc_mid = lf_notice_env["anchor"]

            def _monthly_set(yr: int, token: str, sha: str, vint: str) -> dict[str, Any]:
                pub = _unix(yr + 1, 2, 15)
                av = _unix(yr + 1, 2, 16)
                src = _source_pin(f"rcpt_ppi_{yr}", sha, f"bls:WPSFD4:{yr}", vint, pub, av, terms_dig)
                return {
                    "series_id": "WPSFD4",
                    "calendar_year": yr,
                    "release_vintage": vint,
                    "source": src,
                    "observations": [
                        {"month": mo, "raw_token": token, "status": "final"}
                        for mo in range(1, 13)
                    ],
                }

            def _multiplier_payload(pub_mult_tok: str) -> dict[str, Any]:
                n_src = _source_pin("rcpt_n_2026", notice_sha, "FR-2026-09998:p1", "v2026-05", notice_pub_u, notice_avail_u, terms_dig)
                s_src = _source_pin("rcpt_sel_2026", sel_sha, "sel:2026", "v2026-05", notice_pub_u, notice_avail_u, terms_dig)
                a_src = _source_pin("rcpt_adj_2026", adj_sha, "RM26-6:adj", "v2026-05", notice_pub_u, notice_avail_u, terms_dig)
                r_src = _source_pin("rcpt_rnd_2026", rnd_sha, "RM26-6:rnd", "v2026-05", notice_pub_u, notice_avail_u, terms_dig)
                f_src = _source_pin("rcpt_fig_2026", ann_fig_sha, "FR-2026-09998:tbl", "v2026-05", notice_pub_u, notice_avail_u, terms_dig)
                return {
                    "world": WORLD,
                    "index_year": 2026,
                    "notice_version": "v2026-05",
                    "accession": "20260519-3001",
                    "docket": "RM26-6-000",
                    "effective": {"start": idx_start, "end": idx_end},
                    "reporting_utc_offset_seconds": 0,
                    "series_id": "WPSFD4",
                    "authority_fact_ref": "lf-notice-2026",
                    "authority_clause": "CLAUSE-RM26-6-NOTICE",
                    "authority_status": "operative",
                    "notice_source": n_src,
                    "selection_source": s_src,
                    "history": [],
                    "prior_monthly_set": _monthly_set(2024, "100.0", ppi_prior_sha, "bls-2025-02"),
                    "recent_monthly_set": _monthly_set(2025, "105.0", ppi_recent_sha, "bls-2026-02"),
                    "annual_precision": {
                        "type": "published_figures",
                        "decimal_places": 1,
                        "prior": {"year": 2024, "raw_token": "100.0", "source": f_src},
                        "recent": {"year": 2025, "raw_token": "105.0", "source": f_src},
                    },
                    "adjustment_token": "PPI-FG - 0.55%",
                    "signed_adjustment": "-11/2000",
                    "adjustment_source": a_src,
                    "multiplier_rounding_id": "ferc-6dp-half-up",
                    "multiplier_rounding_mode": "half_up",
                    "multiplier_rounding_source": r_src,
                    "published_multiplier_token": pub_mult_tok,
                    "published_multiplier_source": n_src,
                    "legal_selection": {
                        "history_ref": "lf-notice-2026",
                        "interval": {"start": idx_start, "end": idx_end},
                    },
                    "expected_status_witness": notice_status_witness,
                    "published_text_sha256": notice_text_sha,
                    "available_to_decider": {"at": notice_avail_u},
                    "admission_restrictions": {"label": [], "rights": _rights_list(notice_sources, terms_dig)},
                }

            ingest_w("admitted_multiplier_notice", "mn-ok", _multiplier_payload("1.044500"))
            ingest_w("admitted_multiplier_notice", "mn-bad", _multiplier_payload("1.045000"))
            emit_step("bd078.ingest_multiplier_witnesses", (time.monotonic() - t0) * 1000.0, True, "accepted")

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "ratebase", "screen", "--recipe", "multiplier_notice",
                    "--mapping-id", "mn-ok", "--policy-id", "pol-w24",
                    "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_mn_f),
                ],
                "ratebase.screen",
                {
                    "recipe": "multiplier_notice", "mapping_id": "mn-ok", "policy_id": "pol-w24",
                    "cut_unix_secs": cut_unix, "disclosure_use": use_mn,
                },
                None,
            )
            mdata = env.get("data") or {}
            anc_mn_pre = mdata.get("cut_anchor_id") or ""
            mn_fp_pre = mdata.get("view_fingerprint")
            mn_ok = (
                ex == 0
                and env.get("event") == "result"
                and mdata.get("status") == "screen-only"
                and mdata.get("computed_millionths") == 1044500
                and mdata.get("published_millionths") == 1044500
                and mdata.get("matches_published") is True
                and mdata.get("residual_millionths") == 0
                and bool(mn_fp_pre)
            )
            emit_step(
                "bd078.multiplier_notice_matched",
                ms,
                mn_ok,
                "accepted",
                None if mn_ok else f"unexpected multiplier_notice reply rc={ex}: {env}",
                exec_r,
            )

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "ratebase", "screen", "--recipe", "multiplier_notice",
                    "--mapping-id", "mn-bad", "--policy-id", "pol-w24",
                    "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_mn_f),
                ],
                "ratebase.screen",
                {
                    "recipe": "multiplier_notice", "mapping_id": "mn-bad", "policy_id": "pol-w24",
                    "cut_unix_secs": cut_unix, "disclosure_use": use_mn,
                },
                None,
            )
            mref = env.get("refusal") or {}
            mbd = env.get("data") or {}
            mn_bad_ok = (
                ex != 0
                and mref.get("code") == "FPLINE-REF-201"
                and mbd.get("computed_millionths") == 1044500
                and mbd.get("published_millionths") == 1045000
                and mbd.get("residual_millionths") == -500
                and mbd.get("matches_published") is False
            )
            emit_step(
                "bd078.multiplier_notice_published_mismatch",
                ms,
                mn_bad_ok,
                "refused",
                None if mn_bad_ok else f"expected PublishedMismatch diagnostic, got rc={ex}: {env}",
                exec_r,
                {"code": "FPLINE-REF-201", "title": "NoClaimInDomain"},
            )

            # ------------------------------------------------------------------
            # 3. BD-072: CrosswalkHistory get / explain / join + refusals
            # ------------------------------------------------------------------
            t0 = time.monotonic()
            uuid_1 = "11111111-1111-4111-8111-111111111111"
            uuid_2 = "22222222-2222-4222-8222-222222222222"
            xw_v = {"start": _unix(2023, 1, 1), "end": _unix(2027, 1, 1)}
            t_ev = _unix(2025, 1, 1)
            t_co = _unix(2025, 1, 2)
            t_lk1 = _unix(2025, 1, 3)
            t_lk2 = _unix(2025, 1, 4)
            t_sup = _unix(2025, 1, 5)
            xw_parser = {"parser": "fpline.dbf", "parser_version": "1"}
            mod_parser = {"parser": "fpline.fs", "parser_version": "1"}
            reg_parser = {"parser": "fpline.reg", "parser_version": "1"}

            def _xw_snap(
                ref_id: str,
                grain: str,
                raw_s: str,
                cnt_s: str,
                sch_s: str,
                parser_o: dict[str, Any],
                row_lbl: str,
                assertion: dict[str, Any] | None,
            ) -> dict[str, Any]:
                out: dict[str, Any] = {
                    "ref_id": ref_id,
                    "type": "snapshot",
                    "grain": grain,
                    "source_key": f"src-{ref_id}",
                    "url": f"https://ferc.gov/{ref_id}",
                    "retrieved_at_unix": t_ev,
                    "raw_sha256": raw_s,
                    "content_digest": cnt_s,
                    "schema_sha256": sch_s,
                    "parser": parser_o,
                    "table": "T1",
                    "row": row_lbl,
                    "column": "ID",
                    "valid": xw_v,
                    "available_to_decider": {"at": t_ev},
                    "admission_restrictions": {"label": [], "rights": _rights_list([raw_s, cnt_s, sch_s], terms_dig)},
                }
                if assertion is not None:
                    out["issuer_assertion"] = assertion
                return out

            ingest_w("admitted_crosswalk_history", "xw-w24", {
                "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                "evidence": [
                    _xw_snap(
                        "ev_42_1", "ferc_dbf_respondent", xw_dbf_sha, xw_dbf_cnt, xw_dbf_sch, xw_parser, "r1",
                        {"scheme": "ferc_dbf_respondent", "identifier": "42", "entity_kind": "company", "entity_id": uuid_1},
                    ),
                    _xw_snap(
                        "ev_42_2", "ferc_dbf_respondent", xw_dbf_sha, xw_dbf_cnt, xw_dbf_sch, xw_parser, "r2",
                        {"scheme": "ferc_dbf_respondent", "identifier": "42", "entity_kind": "company", "entity_id": uuid_2},
                    ),
                    _xw_snap(
                        "ev_77_1", "ferc_dbf_respondent", xw_dbf_sha, xw_dbf_cnt, xw_dbf_sch, xw_parser, "r3",
                        {"scheme": "ferc_dbf_respondent", "identifier": "77", "entity_kind": "company", "entity_id": uuid_1},
                    ),
                    _xw_snap(
                        "ev_77_2", "ferc_dbf_respondent", xw_dbf_sha, xw_dbf_cnt, xw_dbf_sch, xw_parser, "r4",
                        {"scheme": "ferc_dbf_respondent", "identifier": "77", "entity_kind": "company", "entity_id": uuid_2},
                    ),
                    *(_xw_snap(
                        f"ev_{ident}", "ferc_dbf_respondent", xw_dbf_sha, xw_dbf_cnt, xw_dbf_sch, xw_parser, row,
                        {"scheme": "ferc_dbf_respondent", "identifier": ident, "entity_kind": "company", "entity_id": company},
                    ) for ident, company, row in [("43", uuid_1, "r5"), ("44", uuid_2, "r6")]),
                    _xw_snap("ev_model", "match_model", xw_mod_sha, xw_mod_cnt, xw_mod_sch, mod_parser, "m1", None),
                    _xw_snap("ev_reg", "method_registry", xw_reg_sha, xw_reg_cnt, xw_reg_sch, reg_parser, "g1", None),
                ],
                "companies": [
                    {
                        "id": uuid_1, "legal_name": "Alpha Pipe LLC", "aliases": ["Alpha"], "kind": "pipeline_company",
                        "valid": xw_v, "evidence_refs": ["ev_42_1"],
                        "available_to_decider": {"at": t_co},
                        "admission_restrictions": {"label": [], "rights": _rights_list([xw_dbf_sha], terms_dig)},
                    },
                    {
                        "id": uuid_2, "legal_name": "Beta Pipe LLC", "aliases": ["Beta"], "kind": "pipeline_company",
                        "valid": xw_v, "evidence_refs": ["ev_42_2"],
                        "available_to_decider": {"at": t_co},
                        "admission_restrictions": {"label": [], "rights": _rights_list([xw_dbf_sha], terms_dig)},
                    },
                ],
                "points": [],
                "respondents": [],
                "links": [
                    *({
                        "ref_id": f"lk_{ident}", "scheme": "ferc_dbf_respondent", "identifier": ident,
                        "entity_kind": "company", "entity_id": company, "valid": xw_v,
                        "method": {"type": "issuer_exact", "evidence_ref": f"ev_{ident}"},
                        "evidence_refs": [f"ev_{ident}"],
                        "available_to_decider": {"at": t_lk1},
                        "admission_restrictions": {"label": [], "rights": _rights_list([xw_dbf_sha], terms_dig)},
                    } for ident, company in [("43", uuid_1), ("44", uuid_2)]),
                    {
                        "ref_id": "lk_old", "scheme": "ferc_dbf_respondent", "identifier": "42",
                        "entity_kind": "company", "entity_id": uuid_1, "valid": xw_v,
                        "method": {"type": "issuer_exact", "evidence_ref": "ev_42_1"},
                        "evidence_refs": ["ev_42_1"],
                        "available_to_decider": {"at": t_lk1},
                        "admission_restrictions": {"label": [], "rights": _rights_list([xw_dbf_sha], terms_dig)},
                    },
                    {
                        "ref_id": "lk_new", "scheme": "ferc_dbf_respondent", "identifier": "42",
                        "entity_kind": "company", "entity_id": uuid_2, "valid": xw_v,
                        "method": {"type": "issuer_exact", "evidence_ref": "ev_42_2"},
                        "evidence_refs": ["ev_42_2"],
                        "available_to_decider": {"at": t_lk2},
                        "admission_restrictions": {"label": [], "rights": _rights_list([xw_dbf_sha], terms_dig)},
                    },
                    *({
                        "ref_id": ref, "scheme": "ferc_dbf_respondent", "identifier": ident,
                        "entity_kind": "company", "entity_id": uuid_1, "valid": xw_v,
                        "method": {
                            "type": "statistical",
                            "technique": "normalized_name",
                            "prior": "0.1",
                            "model_source": xw_mod_cnt,
                            "model_registry": xw_reg_cnt,
                            "features": [
                                {"feature": "name", "m": "0.95", "u": "0.02", "comparison": "agree"},
                                {"feature": "states", "m": "0.95", "u": "0.05", **state_comparison},
                            ],
                        },
                        "evidence_refs": ["ev_model", "ev_reg"],
                        "available_to_decider": {"at": t_lk1},
                        "admission_restrictions": {"label": [], "rights": _rights_list([xw_mod_sha, xw_mod_cnt, xw_reg_sha, xw_reg_cnt], terms_dig)},
                    } for ref, ident, state_comparison in [
                        ("lk_stat", "88", {"comparison": "unavailable", "unavailable_reason": "page514-missing"}),
                        ("lk_strong", "89", {"comparison": "agree"}),
                    ]),
                    {
                        "ref_id": "lk_c1", "scheme": "ferc_dbf_respondent", "identifier": "77",
                        "entity_kind": "company", "entity_id": uuid_1, "valid": xw_v,
                        "method": {"type": "issuer_exact", "evidence_ref": "ev_77_1"},
                        "evidence_refs": ["ev_77_1"],
                        "available_to_decider": {"at": t_lk1},
                        "admission_restrictions": {"label": [], "rights": _rights_list([xw_dbf_sha], terms_dig)},
                    },
                    {
                        "ref_id": "lk_c2", "scheme": "ferc_dbf_respondent", "identifier": "77",
                        "entity_kind": "company", "entity_id": uuid_2, "valid": xw_v,
                        "method": {"type": "issuer_exact", "evidence_ref": "ev_77_2"},
                        "evidence_refs": ["ev_77_2"],
                        "available_to_decider": {"at": t_lk2},
                        "admission_restrictions": {"label": [], "rights": _rights_list([xw_dbf_sha], terms_dig)},
                    },
                ],
                "events": [{
                    "type": "supersede",
                    "predecessor_ref": "lk_old",
                    "successor_ref": "lk_new",
                    "valid": xw_v,
                    "evidence_refs": ["ev_42_2"],
                    "available_to_decider": {"at": t_sup},
                    "admission_restrictions": {"label": [], "rights": _rights_list([xw_dbf_sha], terms_dig)},
                }],
            })
            emit_step("bd072.ingest_crosswalk_history", (time.monotonic() - t0) * 1000.0, True, "accepted")

            valid_at_u = _unix(2025, 6, 1)
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "alignment", "xwalk", "get",
                    "--history-id", "xw-w24", "--scheme", "ferc_dbf_respondent", "--identifier", "42",
                    "--policy-id", "pol-w24", "--cut-unix-secs", str(cut_unix),
                    "--valid-at-unix-secs", str(valid_at_u), "--join-floor", "0.95",
                    "--disclosure-use-file", str(use_xw_f),
                ],
                "alignment.xwalk.get",
                {
                    "history_id": "xw-w24", "scheme": "ferc_dbf_respondent", "identifier": "42",
                    "policy_id": "pol-w24", "cut_unix_secs": cut_unix,
                    "valid_at_unix_secs": valid_at_u, "join_floor": "0.95", "disclosure_use": use_xw,
                },
                None,
            )
            xdata = env.get("data") or {}
            djoin = xdata.get("decision_join") or {}
            cands = xdata.get("candidates") or []
            known_cands = [c for c in cands if c.get("state") == "known"]
            retired_cands = [c for c in cands if c.get("state") == "retired"]
            anc_xw_pre = xdata.get("cut_anchor_id") or ""
            xw_fp_pre = xdata.get("view_fingerprint")
            xw_ok = (
                ex == 0
                and env.get("event") == "result"
                and djoin.get("entity_id") == uuid_2
                and len(known_cands) == 1
                and len(retired_cands) == 1
                and xdata.get("lifecycle_event_count") == 1
            )
            emit_step(
                "bd072.crosswalk_history_supersede_and_join",
                ms,
                xw_ok,
                "accepted",
                None if xw_ok else f"unexpected crosswalk get rc={ex}: {env}",
                exec_r,
            )

            known_lid = known_cands[0]["link_id"] if known_cands else "00" * 32
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "alignment", "xwalk", "explain",
                    "--history-id", "xw-w24", "--link-id", known_lid,
                    "--policy-id", "pol-w24", "--cut-unix-secs", str(cut_unix),
                    "--valid-at-unix-secs", str(valid_at_u),
                    "--disclosure-use-file", str(use_xw_f),
                ],
                "alignment.xwalk.explain",
                {
                    "history_id": "xw-w24", "link_id": known_lid,
                    "policy_id": "pol-w24", "cut_unix_secs": cut_unix,
                    "valid_at_unix_secs": valid_at_u, "disclosure_use": use_xw,
                },
                None,
            )
            ex_d = env.get("data") or {}
            winner = next((c for c in ex_d.get("candidates", []) if c["link_id"] == known_lid), {})
            issuer = winner.get("method") or {}
            support = next((e for e in ex_d.get("evidence", []) if e["evidence_id"] == issuer.get("evidence_id")), {})
            quotes = {q["source_ref"]: q["text"] for q in ex_d.get("untrusted", [])}
            xwe_ok = (
                ex == 0
                and env.get("event") == "result"
                and ex_d.get("engine") == "fpline-crosswalk::history::CrosswalkHistory::explain"
                and ex_d.get("identifier") == "42"
                and issuer.get("type") == "issuer_exact"
                and issuer.get("evidence_id") in winner.get("evidence_ids", [])
                and support.get("source_sha256") == xw_dbf_sha
                and quotes.get(support.get("url_ref")) == "https://ferc.gov/ev_42_2"
                and quotes.get(support["locator"]["row_ref"]) == "r2"
                and any(event["kind"] == "supersede" and event["successor"] == known_lid
                        and event["predecessor"] == retired_cands[0]["link_id"]
                        for event in ex_d.get("lifecycle_events", []))
            )
            emit_step(
                "bd072.crosswalk_history_explain",
                ms,
                xwe_ok,
                "accepted",
                None if xwe_ok else f"unexpected crosswalk explain rc={ex}: {env}",
                exec_r,
            )

            def explain_score(ref: str):
                return cli.invoke(
                    cred_path,
                    ["alignment", "xwalk", "explain", ref, "--history-id", "xw-w24",
                     "--policy-id", "pol-w24", "--cut-unix-secs", str(cut_unix),
                     "--valid-at-unix-secs", str(valid_at_u), "--disclosure-use-file", str(use_xw_f)],
                    "alignment.xwalk.explain",
                    {"history_id": "xw-w24", "link_id": ref, "policy_id": "pol-w24",
                     "cut_unix_secs": cut_unix, "valid_at_unix_secs": valid_at_u, "disclosure_use": use_xw},
                    None,
                )

            ex, env, _, exec_r, ms = explain_score("lk_stat")
            stats = (env.get("data") or {}).get("candidates", [])
            score = stats[0]["method"] if len(stats) == 1 else {}
            parts = {p["feature"]: p for p in score.get("contributions", [])}
            # Independent two-hypothesis Bayes calculation. An absent state contributes no likelihood.
            posterior = 0.1 * 0.95 / (0.1 * 0.95 + 0.9 * 0.02)
            score_ok = (
                ex == 0 and score.get("type") == "statistical" and stats[0]["state"] == "estimated"
                and set(parts) == {"name", "states"}
                and parts["states"] == {"feature": "states", "comparison": "unavailable",
                                        "reason": "page514-missing", "weight": None}
                and math.isclose(parts["name"]["weight"], math.log(0.95 / 0.02))
                and math.isclose(score["weight"], parts["name"]["weight"])
                and math.isclose(score["posterior"], posterior)
                and math.isclose(stats[0]["confidence_exact"], posterior)
            )
            emit_step("bd072.missing_feature_is_neutral", ms, score_ok, "accepted",
                      None if score_ok else f"unexpected score {env}", exec_r)
            ex, env, _, exec_r, ms = explain_score("lk_strong")
            strong = (env.get("data") or {}).get("candidates", [])
            match_mass = 0.1 * 0.95 * 0.95
            strong_ok = (
                ex == 0 and len(strong) == 1 and strong[0]["state"] == "estimated"
                and strong[0]["proposed_state"] == "known" and strong[0]["confidence_exact"] > 0.98
                and math.isclose(strong[0]["confidence_exact"], match_mass / (match_mass + 0.9 * 0.02 * 0.05))
                and strong[0]["method"]["model_digest"] == score.get("model_digest")
                and strong[0]["method"]["weight"] == sum(p["weight"] for p in strong[0]["method"]["contributions"])
            )
            emit_step("bd072.high_score_requires_audit", ms, strong_ok, "accepted",
                      None if strong_ok else f"unexpected high score {env}", exec_r)

            partial_use = dict(use_xw, sources=_rights_list([xw_dbf_sha, xw_dbf_cnt, xw_dbf_sch], terms_dig))
            partial_file = wfile("dbf_only", partial_use)

            def compare_dbf(second: str, at: int = cut_unix, anchor: str = anc_xw_pre, partial: bool = False,
                            floor: str | None = None):
                usage, path = (partial_use, partial_file) if partial else (use_xw, use_xw_f)
                right = f"ferc_dbf_respondent:{second}"
                argv = ["alignment", "xwalk", "get", "ferc_dbf_respondent:42", "--compare-to", right,
                        "--history-id", "xw-w24", "--policy-id", "pol-w24", "--cut-unix-secs", str(at),
                        "--valid-at-unix-secs", str(valid_at_u), "--disclosure-use-file", str(path)]
                request = {"history_id": "xw-w24", "scheme": "ferc_dbf_respondent", "identifier": "42",
                           "compare_to": right, "policy_id": "pol-w24", "cut_unix_secs": at,
                           "valid_at_unix_secs": valid_at_u, "disclosure_use": usage}
                if anchor:
                    argv.extend(["--as-of", anchor])
                    request["as_of"] = anchor
                if floor is not None:
                    argv.extend(["--join-floor", floor])
                    request["join_floor"] = floor
                return cli.invoke(cred_path, argv, "alignment.xwalk.get", request, None)

            for label, second, at, left_id, right_id in [
                ("before_supersession", "43", t_lk1, uuid_1, uuid_1),
                ("different_company", "43", cut_unix, uuid_2, uuid_1),
                ("same_company", "44", cut_unix, uuid_2, uuid_2),
            ]:
                rc, pair_env, _, execution, ms = compare_dbf(second, at)
                pair = pair_env.get("data") or {}
                pair_ok = (
                    rc == 0 and pair.get("same_company") is (left_id == right_id)
                    and pair["left"]["decision_join"]["entity_id"] == left_id
                    and pair["right"]["decision_join"]["entity_id"] == right_id
                    and len(pair["comparison_digest"]) == 64
                )
                emit_step(f"bd072.{label}", ms, pair_ok, "accepted",
                          None if pair_ok else f"unexpected comparison {pair_env}", execution)
            pair_digest = pair.get("comparison_digest")
            for second, partial, floor, code, title in [
                ("77", False, None, "FPLINE-REF-248", "ConflictedLinkJoin"),
                ("88", False, None, "FPLINE-REF-210", "CrosswalkBelowFloor"),
                ("89", False, "0", "FPLINE-REF-210", "CrosswalkBelowFloor"),
                ("88", True, None, "FPLINE-REF-344", "GrantConditionsExceeded"),
                ("99", False, None, "FPLINE-REF-201", "CrosswalkUnavailable"),
            ]:
                rc, refused, _, execution, ms = compare_dbf(second, partial=partial, floor=floor)
                refusal_ok = (rc != 0 and (refused.get("refusal") or {}).get("code") == code
                              and not refused.get("data") and uuid_1 not in str(refused) and uuid_2 not in str(refused))
                emit_step(f"bd072.compare_{second}_refused_{code[-3:]}", ms, refusal_ok, "refused",
                          None if refusal_ok else f"unexpected refusal {refused}", execution,
                          {"code": code, "title": title})

            # BD-072 negative 1: statistical link below qualification -> 210 CrosswalkBelowFloor
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "alignment", "xwalk", "get",
                    "--history-id", "xw-w24", "--scheme", "ferc_dbf_respondent", "--identifier", "88",
                    "--policy-id", "pol-w24", "--cut-unix-secs", str(cut_unix),
                    "--valid-at-unix-secs", str(valid_at_u), "--join-floor", "0.90",
                    "--disclosure-use-file", str(use_xw_f),
                ],
                "alignment.xwalk.get",
                {
                    "history_id": "xw-w24", "scheme": "ferc_dbf_respondent", "identifier": "88",
                    "policy_id": "pol-w24", "cut_unix_secs": cut_unix,
                    "valid_at_unix_secs": valid_at_u, "join_floor": "0.90", "disclosure_use": use_xw,
                },
                None,
            )
            stat_ok = ex != 0 and (env.get("refusal") or {}).get("code") == "FPLINE-REF-210"
            emit_step(
                "bd072.statistical_join_below_floor_210",
                ms,
                stat_ok,
                "refused",
                None if stat_ok else f"expected 210 CrosswalkBelowFloor, got rc={ex}: {env}",
                exec_r,
                {"code": "FPLINE-REF-210", "title": "CrosswalkBelowFloor"},
            )

            # BD-072 negative 2: conflicting exact links -> 248 ConflictedLinkJoin
            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "alignment", "xwalk", "get",
                    "--history-id", "xw-w24", "--scheme", "ferc_dbf_respondent", "--identifier", "77",
                    "--policy-id", "pol-w24", "--cut-unix-secs", str(cut_unix),
                    "--valid-at-unix-secs", str(valid_at_u), "--join-floor", "0.90",
                    "--disclosure-use-file", str(use_xw_f),
                ],
                "alignment.xwalk.get",
                {
                    "history_id": "xw-w24", "scheme": "ferc_dbf_respondent", "identifier": "77",
                    "policy_id": "pol-w24", "cut_unix_secs": cut_unix,
                    "valid_at_unix_secs": valid_at_u, "join_floor": "0.90", "disclosure_use": use_xw,
                },
                None,
            )
            conf_ok = ex != 0 and (env.get("refusal") or {}).get("code") == "FPLINE-REF-248"
            emit_step(
                "bd072.conflicted_exact_links_248",
                ms,
                conf_ok,
                "refused",
                None if conf_ok else f"expected 248 ConflictedLinkJoin, got rc={ex}: {env}",
                exec_r,
                {"code": "FPLINE-REF-248", "title": "ConflictedLinkJoin"},
            )

            # ------------------------------------------------------------------
            # 4. BD-076: Workpaper Kahn reproduction (`workpaper_kahn`)
            # ------------------------------------------------------------------
            t0 = time.monotonic()
            bm_basis = _bm_basis(basis_bm_src)
            wp_avail = {"at": _unix(2026, 4, 25)}
            wp_rows = []
            elig_spec = [
                ("C000101", "1000000", "1050000", "500000", "500000"),
                ("C000102", "2000000", "2200000", "1000000", "1000000"),
                ("C000103", "1500000", "1680000", "750000", "750000"),
                ("C000104", "3000000", "3450000", "1500000", "1500000"),
                ("C000105", "1200000", "1440000", "600000", "600000"),
            ]
            for idx, (cid, bc, ec, bb, eb) in enumerate(elig_spec, start=2):
                wp_rows.append({
                    "cid": {"sheet": "Data", "a1": f"A{idx}", "raw": cid},
                    "disposition": {
                        "type": "eligible",
                        "base": {
                            "year": 2019,
                            "cost": {"sheet": "Data", "a1": f"B{idx}", "raw": bc},
                            "currency": "USD",
                            "barrel_miles": {"sheet": "Data", "a1": f"C{idx}", "raw": bb},
                            "barrel_mile_basis": bm_basis,
                        },
                        "end": {
                            "year": 2024,
                            "cost": {"sheet": "Data", "a1": f"D{idx}", "raw": ec},
                            "currency": "USD",
                            "barrel_miles": {"sheet": "Data", "a1": f"E{idx}", "raw": eb},
                            "barrel_mile_basis": bm_basis,
                        },
                    },
                })
            wp_rows.append({
                "cid": {"sheet": "Data", "a1": "A7", "raw": "C000106"},
                "disposition": {
                    "type": "excluded",
                    "reason": {"sheet": "Data", "a1": "F7", "raw": "incomplete_2019"},
                    "evidence": [{"type": "exclusion", "digest": wp_excl_dig}],
                },
            })
            wp_env = ingest_w("admitted_ratebase_workpaper", "wp-w24", {
                "world": WORLD,
                "source_sha256": wp_book_sha,
                "accession": "20260424-4000",
                "vintage": "final-2026",
                "publication_time": wp_avail,
                "mapping_digest": wp_map_dig,
                "base_year": 2019,
                "end_year": 2024,
                "declared_cids": ["C000101", "C000102", "C000103", "C000104", "C000105", "C000106"],
                "rows": wp_rows,
                "ppi": {
                    "series": {"sheet": "PPI", "a1": "A1", "raw": "WPSFD4"},
                    "base_year": 2019,
                    "end_year": 2024,
                    "base": {"sheet": "PPI", "a1": "B1", "raw": "200.0"},
                    "end": {"sheet": "PPI", "a1": "B2", "raw": "220.0"},
                },
                "quantiles": {
                    "convention": "type7",
                    "lower_formula": {"sheet": "Exh1", "a1": "C8", "raw": "=PERCENTILE.INC(G2:G6,0.1)"},
                    "upper_formula": {"sheet": "Exh1", "a1": "C9", "raw": "=PERCENTILE.INC(G2:G6,0.9)"},
                },
                "sources": [
                    {
                        "source": {"type": "workbook", "digest": wp_book_sha},
                        "available_to_decider": wp_avail,
                        "admission_restrictions": {"label": [], "rights": _rights_list([wp_book_sha], terms_dig)},
                    },
                    {
                        "source": {"type": "mapping", "digest": wp_map_dig},
                        "available_to_decider": wp_avail,
                        "admission_restrictions": {"label": [], "rights": _rights_list([wp_map_dig], terms_dig)},
                    },
                    {
                        "source": {"type": "basis", "digest": basis_bm_src},
                        "available_to_decider": wp_avail,
                        "admission_restrictions": {"label": [], "rights": _rights_list([basis_bm_src], terms_dig)},
                    },
                    {
                        "source": {"type": "exclusion", "digest": wp_excl_dig},
                        "available_to_decider": wp_avail,
                        "admission_restrictions": {"label": [], "rights": _rights_list([wp_excl_dig], terms_dig)},
                    },
                ],
                "available_to_decider": wp_avail,
                "admission_restrictions": {"label": [], "rights": _rights_list([wp_book_sha], terms_dig)},
            })
            anc_final = wp_env["anchor"]
            emit_step("bd076.ingest_workpaper_witness", (time.monotonic() - t0) * 1000.0, True, "accepted")

            ex, env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "ratebase", "screen", "--recipe", "workpaper_kahn",
                    "--mapping-id", "wp-w24", "--policy-id", "pol-w24",
                    "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_wp_f),
                ],
                "ratebase.screen",
                {
                    "recipe": "workpaper_kahn", "mapping_id": "wp-w24", "policy_id": "pol-w24",
                    "cut_unix_secs": cut_unix, "disclosure_use": use_wp,
                },
                None,
            )
            wdata = env.get("data") or {}
            wp_fp_pre = wdata.get("calculation_fingerprint")
            wp_kahn_pre = wdata.get("kahn_receipt_digest")
            wp_ok = (
                ex == 0
                and env.get("event") == "result"
                and wdata.get("status") == "screen-only"
                and wdata.get("eligible_count") == 5
                and int(wdata.get("retained_count") or 0) >= 1
                and wdata.get("ppi_growth") == "1/10"
                and bool(wp_fp_pre)
                and bool(wp_kahn_pre)
            )
            emit_step(
                "bd076.workpaper_kahn_screen",
                ms,
                wp_ok,
                "accepted",
                None if wp_ok else f"unexpected workpaper_kahn reply rc={ex}: {env}",
                exec_r,
            )

            # ------------------------------------------------------------------
            # 5. BD-027: Composable anchor.diff + --subject filter
            # ------------------------------------------------------------------
            rc1, env1, _, ex1, ms1 = cli.invoke(
                cred_path,
                ["anchor", "diff", "--from", anc_early, "--to", anc_mid],
                "anchor.diff",
                {"from": anc_early, "to": anc_mid},
                None,
            )
            rc2, env2, _, _, _ = cli.invoke(
                cred_path,
                ["anchor", "diff", "--from", anc_mid, "--to", anc_final],
                "anchor.diff",
                {"from": anc_mid, "to": anc_final},
                None,
            )
            rc3, env3, _, _, _ = cli.invoke(
                cred_path,
                ["anchor", "diff", "--from", anc_early, "--to", anc_final],
                "anchor.diff",
                {"from": anc_early, "to": anc_final},
                None,
            )
            e1 = (env1.get("data") or {}).get("entries") or []
            e2 = (env2.get("data") or {}).get("entries") or []
            e3 = (env3.get("data") or {}).get("entries") or []
            diff_ok = rc1 == 0 and rc2 == 0 and rc3 == 0 and len(e1) > 0 and len(e2) > 0 and (e1 + e2) == e3
            emit_step(
                "bd027.anchor_diff_composable_suffix",
                ms1,
                diff_ok,
                "accepted",
                None if diff_ok else f"anchor.diff mismatch rc=({rc1},{rc2},{rc3}) lens=({len(e1)},{len(e2)},{len(e3)})",
                ex1,
            )

            rcf, envf, _, exf, msf = cli.invoke(
                cred_path,
                ["anchor", "diff", "--from", anc_early, "--to", anc_final, "--subject", "wp-w24"],
                "anchor.diff",
                {"from": anc_early, "to": anc_final, "subject": "wp-w24"},
                None,
            )
            ef = (envf.get("data") or {}).get("entries") or []
            filt_ok = (
                rcf == 0
                and len(ef) == 1
                and ef[0].get("subject") == "wp-w24"
                and ef[0].get("kind") == "witness.admitted_ratebase_workpaper"
            )
            emit_step(
                "bd027.anchor_diff_subject_filter",
                msf,
                filt_ok,
                "accepted",
                None if filt_ok else f"unexpected filtered anchor.diff rc={rcf}: {envf}",
                exf,
            )

            # ------------------------------------------------------------------
            # 6. Daemon restart + deterministic replay + replay.verify
            # ------------------------------------------------------------------
            km._stop_daemon(proc)
            proc = km._start_daemon(fplined_bin, data_dir, sock_path, cred_path, owner_cred, ci_cred)

            rc_m, env_m, _, ex_m, ms_m = cli.invoke(
                cred_path,
                [
                    "ratebase", "screen", "--recipe", "multiplier_notice",
                    "--mapping-id", "mn-ok", "--policy-id", "pol-w24",
                    "--as-of", anc_mn_pre, "--cut-unix-secs", str(cut_unix),
                    "--disclosure-use-file", str(use_mn_f),
                ],
                "ratebase.screen",
                {
                    "recipe": "multiplier_notice", "mapping_id": "mn-ok", "policy_id": "pol-w24",
                    "as_of": anc_mn_pre, "cut_unix_secs": cut_unix, "disclosure_use": use_mn,
                },
                None,
            )
            rc_x, env_x, _, _, _ = cli.invoke(
                cred_path,
                [
                    "alignment", "xwalk", "get",
                    "--history-id", "xw-w24", "--scheme", "ferc_dbf_respondent", "--identifier", "42",
                    "--policy-id", "pol-w24", "--as-of", anc_xw_pre, "--cut-unix-secs", str(cut_unix),
                    "--valid-at-unix-secs", str(valid_at_u), "--join-floor", "0.95",
                    "--disclosure-use-file", str(use_xw_f),
                ],
                "alignment.xwalk.get",
                {
                    "history_id": "xw-w24", "scheme": "ferc_dbf_respondent", "identifier": "42",
                    "policy_id": "pol-w24", "as_of": anc_xw_pre, "cut_unix_secs": cut_unix,
                    "valid_at_unix_secs": valid_at_u, "join_floor": "0.95", "disclosure_use": use_xw,
                },
                None,
            )
            rc_w, env_w, _, _, _ = cli.invoke(
                cred_path,
                [
                    "ratebase", "screen", "--recipe", "workpaper_kahn",
                    "--mapping-id", "wp-w24", "--policy-id", "pol-w24",
                    "--as-of", anc_final, "--cut-unix-secs", str(cut_unix),
                    "--disclosure-use-file", str(use_wp_f),
                ],
                "ratebase.screen",
                {
                    "recipe": "workpaper_kahn", "mapping_id": "wp-w24", "policy_id": "pol-w24",
                    "as_of": anc_final, "cut_unix_secs": cut_unix, "disclosure_use": use_wp,
                },
                None,
            )
            rc_pair, replay_pair, _, _, _ = compare_dbf("44", anchor=anc_xw_pre)
            restart_ok = (
                rc_m == 0 and rc_x == 0 and rc_w == 0
                and rc_pair == 0 and pair_digest is not None
                and (replay_pair.get("data") or {}).get("comparison_digest") == pair_digest
                and (env_m.get("data") or {}).get("view_fingerprint") == mn_fp_pre
                and (env_x.get("data") or {}).get("view_fingerprint") == xw_fp_pre
                and (env_w.get("data") or {}).get("calculation_fingerprint") == wp_fp_pre
                and (env_w.get("data") or {}).get("kahn_receipt_digest") == wp_kahn_pre
            )
            emit_step(
                "w24.restart_replay_determinism",
                ms_m,
                restart_ok,
                "accepted",
                None if restart_ok else f"post-restart drift: rc=({rc_m},{rc_x},{rc_w})",
                ex_m,
            )

            rc_v, env_v, _, ex_v, ms_v = cli.invoke(
                cred_path,
                ["replay", "verify", anc_final],
                "replay.verify",
                {"anchor": anc_final},
                None,
            )
            vdata = env_v.get("data") or {}
            ver_ok = (
                rc_v == 0
                and vdata.get("verified") is True
                and int(vdata.get("witness_records_verified") or 0) >= 18
            )
            emit_step(
                "w24.replay_verify_final",
                ms_v,
                ver_ok,
                "accepted",
                None if ver_ok else f"replay.verify failed rc={rc_v}: {env_v}",
                ex_v,
            )
        except Exception as exc:
            emit_step("w24.harness_error", 0.0, False, "refused", str(exc) or "runtime error", None)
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
        expected_bead="BD-084",
        expected_bin_digests=expected_bins,
        log_path=str(out_log),
    )
    return {
        "bead": "BD-084",
        "covers": ["BD-084", "BD-057", "BD-078", "BD-410", "BD-072", "BD-076", "BD-027"],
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
        sys.stderr.write("usage: bd084_078_072_076_027_live_engines.py <repo_root> <out_log> <fplined_bin> [fpline_bin]\n")
        return 2
    repo_root = Path(argv[1]).resolve()
    out_log = Path(argv[2])
    fplined_bin = argv[3]
    fpline_bin = argv[4] if len(argv) > 4 else ""
    summary = _run_suite(repo_root, out_log, fplined_bin, fpline_bin)
    print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
    return 0 if summary["verdict"] == "PASS" and summary["steps_fail"] == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
