"""Real-binary fpline CLI -> fplined Unix-socket E2E driver for Wave-20/21 live witness & 4 M0 engines."""

from __future__ import annotations

import hashlib
import json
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
SOURCE_SHA = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
DAY = 86_400
P700_LINES = ["1", "2", "3", "4", "7c", "8", "9"]
FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd091.witness_cli_fault_library.v1")


def _h(label: str) -> str:
    return tl.blake3_bytes(label.encode("utf-8")).split(":", 1)[1]


def _unix(y: int, m: int, d: int) -> int:
    return int(datetime(y, m, d, 0, 0, 0, tzinfo=timezone.utc).timestamp())


def _short_tmp_parent() -> str | None:
    cur = os.environ.get("TMPDIR", "/tmp")
    return "/tmp" if len(cur) > 70 else None


def run_suite(repo_root: str, fplined_bin: str, fpline_bin: str, out_log: str) -> int:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    concept_sha = hashlib.sha256((Path(repo_root) / "registries/ferc_xbrl_concepts/2025-v0.toml").read_bytes()).hexdigest()
    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    verbs_dig = tl.blake3_file(str(Path(repo_root) / "registries/verbs.toml"))
    lock_dig = tl.blake3_file(str(Path(repo_root) / "franken-stack.lock"))
    git_label, commit_dig = tl.commit_digest(repo_root, [fplined_dig, verbs_dig, lock_dig])
    fixtures_dig = tl.blake3_bytes(f"w21-witness-cli:{concept_sha}:{SOURCE_SHA}".encode("utf-8"))

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": fixtures_dig,
        "mutation_library": FAULT_LIB_DIGEST,
        "registry": verbs_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-091",
        repo_root=repo_root,
        script_path=str(Path(repo_root) / "tests/e2e/bd091_witness_cli"),
        build_profile="debug",
        start_inputs=start_inputs,
        git_label=git_label,
    )

    def ok_step(step_id: str, elapsed_ms: float, cond: bool, decision: str, why: str | None = None, exec_rec: dict[str, Any] | None = None, refusal: dict[str, str] | None = None) -> None:
        writer.emit(
            step=step_id,
            inputs={},
            expected={"t": "bool", "v": True, "src": "spec:BD-091"},
            observed={"t": "bool", "v": cond},
            cmp_op="eq",
            verdict="PASS" if cond else "FAIL",
            decision=decision,
            reason=None if cond else (why or f"{step_id} failed"),
            refusal=refusal,
            fault=None,
            exec_rec=exec_rec,
            elapsed_ms=elapsed_ms,
        )

    with tempfile.TemporaryDirectory(prefix="fpl_w21_", dir=_short_tmp_parent()) as td:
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
            ok_step("daemon.start", (time.monotonic() - t0) * 1000.0, True, "accepted")

            def write_json_file(name: str, obj: dict[str, Any]) -> Path:
                p = files_dir / f"{name}.json"
                p.write_text(json.dumps(obj, separators=(",", ":")), encoding="utf-8")
                return p

            def ingest_w(kind: str, subj: str, payload: dict[str, Any]) -> tuple[str, str]:
                pfile = write_json_file(f"w_{subj}", payload)
                key = f"fpline1:{WORLD}:raw:w21:{subj}:NT:g0"
                argv = ["filing", "ingest", "--record-kind", kind, "--subject", subj, "--payload-file", str(pfile)]
                args = {"record_kind": kind, "subject": subj, "payload": payload}
                ex, env, _raw, _s, _ms = cli.invoke(cred_path, argv, "filing.ingest", args, key)
                if ex != 0:
                    raise RuntimeError(f"ingest {kind}/{subj} failed rc={ex}: {env}")
                d = env["data"]
                return d["canonical_id"], d["cas_root"]

            a_start, a_end = _unix(2025, 1, 1), _unix(2026, 1, 1)
            pub_ts, cut_ts = a_end + 10 * DAY, a_end + 40 * DAY
            obs_pol, map_dig, terms_dig = _h("w21-obs"), _h("w21-map"), _h("w21-terms")

            t0 = time.monotonic()
            ingest_w("admitted_disclosure_policy", "pol-1", {
                "epoch": 1,
                "worlds": [{"world": WORLD, "label": []}],
                "entitlements": [{
                    "id": "ent-1", "principal": PRINCIPAL, "world": WORLD,
                    "compartments": ["internal"], "purposes": ["analysis"],
                    "access": "content", "validity": {"start": 0, "end": 4000000000},
                }],
                "rights": [{
                    "id": "rg-1", "source": SOURCE_SHA, "terms": terms_dig, "world": WORLD,
                    "recipients": [PRINCIPAL], "purposes": ["analysis"],
                    "venues": [{"type": "internal", "name": "internal-rev-cos"}, {"type": "external", "name": "ext-review"}],
                    "forms": ["typed_value"], "validity": {"start": 0, "end": 4000000000},
                }],
            })
            ingest_w("admitted_legal_fact", "f6-act-2025", {
                "kind": "filing_act", "issuer": {"type": "transporter", "id": "C001060"},
                "instrument": {"identity": "f6-2025", "version": "original", "locator": "form6/2025"},
                "act": {"actor": "filer", "role": "officer", "world": WORLD, "at": pub_ts, "receipt": _h("f6-act"), "origin": "ingested"},
                "payload": {"type": "clause", "locator": "form6/2025/cover", "text_sha256": SOURCE_SHA},
                "time": {"act_time": {"at": pub_ts}, "effective": {"start": a_start, "end": a_end}, "publication_time": {"at": pub_ts}, "record_time": {"source": "filing", "observed_at": pub_ts, "offset_bound": 0}},
                "status": "filed", "jurisdiction": "ica", "provenance": {"sources": [SOURCE_SHA]},
                "input_restrictions": [{"kind": "source", "id": SOURCE_SHA, "label": [], "rights": []}],
                "confidentiality": [], "rights": [], "available_to_decider": {"at": pub_ts},
            })

            def cell_payload(page: str, line: str, minor: int) -> dict[str, Any]:
                return {
                    "world": WORLD,
                    "key": {"cell": {"respondent": "C001060", "form": "6", "period": {"start": a_start, "end": a_end}, "locator": {"type": "page_line", "page": page, "line": line, "column": "current-year"}}, "vintage": "originally_filed"},
                    "filing_id": "f6-2025", "filing_act_ref": "f6-act-2025",
                    "value": {"type": "money", "ccy": "USD", "minor": str(minor)},
                    "publication_time": {"at": pub_ts}, "raw_token": str(minor), "source_sha256": SOURCE_SHA,
                    "extraction": {"parser": "xbrl", "parser_version": "v1"}, "available_to_decider": {"at": pub_ts},
                }

            ff_l1_id, _ = ingest_w("admitted_filing_fact", "p700-l1", cell_payload("700", "1", 30000))
            for subj, line, val in [("p700-l2", "2", 20000), ("p700-l3", "3", 5000), ("p700-l4", "4", 5000), ("p700-l7c", "7c", 25000), ("p700-l8", "8", 15000), ("p700-l9", "9", 100000), ("p700-l10", "10", 84000)]:
                ingest_w("admitted_filing_fact", subj, cell_payload("700", line, val))
            ingest_w("admitted_filing_fact", "rev-neg-1", cell_payload("detail", "neg-1", 84000))

            neg_issued = a_start - DAY
            neg_lf_id, neg_wit = ingest_w("admitted_legal_fact", "lf-neg-1", {
                "kind": "tariff_record", "issuer": {"type": "transporter", "id": "C001060"},
                "instrument": {"identity": "neg-1", "version": "v1", "locator": "synthetic/neg-1/clause"},
                "act": {"actor": "transporter", "role": "officer", "world": WORLD, "at": neg_issued, "receipt": _h("neg-1-act"), "origin": "ingested"},
                "payload": {"type": "clause", "locator": "synthetic/neg-1/clause", "text_sha256": SOURCE_SHA},
                "time": {"act_time": {"at": neg_issued}, "effective": {"start": a_start, "end": a_end}, "publication_time": {"at": neg_issued}, "record_time": {"source": "filing", "observed_at": neg_issued, "offset_bound": 0}},
                "status": "final", "jurisdiction": "ica", "provenance": {"sources": [SOURCE_SHA]},
                "input_restrictions": [{"kind": "source", "id": SOURCE_SHA, "label": [], "rights": []}],
                "confidentiality": [], "rights": [], "available_to_decider": {"at": neg_issued},
            })
            ingest_w("admitted_rev_cos_mapping", "map-2025", {
                "id": "map-2025", "mapping_digest": map_dig,
                "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                "vintage_policy": {"type": "latest_as_known_at", "at": cut_ts},
                "respondent": "C001060", "calendar_year": 2025, "reporting_utc_offset_seconds": 0,
                "revenue": {"cell": {"respondent": "C001060", "form": "6", "period": {"start": a_start, "end": a_end}, "locator": {"type": "page_line", "page": "700", "line": "10", "column": "current-year"}}, "extraction": {"parser": "xbrl", "parser_version": "v1"}, "source_sha256s": [SOURCE_SHA]},
                "filed_cos": {"cell": {"respondent": "C001060", "form": "6", "period": {"start": a_start, "end": a_end}, "locator": {"type": "page_line", "page": "700", "line": "9", "column": "current-year"}}, "extraction": {"parser": "xbrl", "parser_version": "v1"}, "source_sha256s": [SOURCE_SHA]},
                "basis": [{
                    "id": "neg-1",
                    "handoff": {
                        "world": WORLD,
                        "movement": {"carrier": "C001060", "origin": "orig", "destination": "dest", "tariff_item": "neg-1", "customer_scope": {"all_customers": "declared"}, "effective": {"start": a_start, "end": a_end}},
                        "disposition": {"type": "supported", "kind": "negotiated"},
                        "evidence": [{"original_tag": "negotiated", "source_vintage": "v1", "receipt": "rcpt_revcos", "receipt_digest": neg_wit, "source_sha256": SOURCE_SHA, "locator": "synthetic/neg-1/clause", "authority": {"fact": neg_lf_id, "clause": "CLAUSE-neg-1", "status": "operative"}}],
                    },
                    "legal_sources": [{"history_ref": "lf-neg-1", "interval": {"start": a_start, "end": a_end}}],
                    "clauses": [{"clause": "CLAUSE-neg-1", "fact_ref": "lf-neg-1", "locator": "synthetic/neg-1/clause", "text_sha256": SOURCE_SHA}],
                    "revenue": {"cell": {"respondent": "C001060", "form": "6", "period": {"start": a_start, "end": a_end}, "locator": {"type": "page_line", "page": "detail", "line": "neg-1", "column": "current-year"}}, "extraction": {"parser": "xbrl", "parser_version": "v1"}, "source_sha256s": [SOURCE_SHA]},
                }],
                "admission_restrictions": {"rights": [{"source": SOURCE_SHA, "terms": terms_dig}]},
                "available_to_decider": {"at": pub_ts},
            })
            ok_step("witness.ingest_rev_cos_set", (time.monotonic() - t0) * 1000.0, ff_l1_id.startswith("ff_") and neg_lf_id.startswith("lf_"), "accepted")

            # Engine 1: rev_cos::screen via --disclosure-use-file
            rev_use_obj = {"venue": {"type": "internal", "name": "internal-rev-cos"}, "form": "typed_value", "sources": [{"source": SOURCE_SHA, "terms": terms_dig}]}
            rev_use_file = write_json_file("use_rev_internal", rev_use_obj)
            ex, rc_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "rev_cos", "--mapping-id", "map-2025", "--policy-id", "pol-1", "--cut-unix-secs", str(cut_ts), "--disclosure-use-file", str(rev_use_file)],
                "ratebase.screen",
                {"recipe": "rev_cos", "mapping_id": "map-2025", "policy_id": "pol-1", "cut_unix_secs": cut_ts, "disclosure_use": rev_use_obj},
                None,
            )
            if ex != 0 or rc_env["data"]["state"] != "ExplainedNonIndexed" or rc_env["data"]["ratio"] != {"numerator": "21", "denominator": "25"}:
                raise RuntimeError(f"engine1 rev_cos unexpected: rc={ex} env={rc_env}")
            rc_anchor = rc_env["anchor"]
            rc_fp = rc_env["data"]["fingerprint"]
            ok_step("engine1.rev_cos_live", ms, True, "accepted", exec_rec=exec_r)

            # Engines 2 & 3: tariff movement & rollover
            ps, pe = _unix(2024, 7, 1), _unix(2025, 7, 1)
            cs, ce = _unix(2025, 7, 1), _unix(2026, 7, 1)
            m_adm = cs - DAY
            denom = {"id": "BASE-BBL-60F-GSV", "unit": "bbl", "definition": "liquid", "liq_basis": "gsv_60f", "source_ref": "w21:barrel", "source_digest": _h("w21-bbl")}

            def mk_mov(s: int, e: int) -> dict[str, Any]:
                return {"carrier": "C001060", "origin": "orig", "destination": "dest", "tariff_item": "ItemA", "customer_scope": {"specific": "committed"}, "effective": {"start": s, "end": e}}

            def ingest_lf(subj: str, kind: str, issuer: Any, payload: dict[str, Any], s: int, e: int) -> tuple[str, str]:
                at = s - 10 * DAY
                return ingest_w("admitted_legal_fact", subj, {
                    "kind": kind, "issuer": issuer, "instrument": {"identity": subj, "version": "v1", "locator": f"syn/{subj}/clause"},
                    "act": {"actor": "iss", "role": "owner", "world": WORLD, "at": at, "receipt": _h(subj), "origin": "ingested"},
                    "payload": payload, "time": {"act_time": {"at": at}, "effective": {"start": s, "end": e}, "publication_time": {"at": at + 1}, "record_time": {"source": "filing", "observed_at": at + 1, "offset_bound": 0}},
                    "status": "final", "jurisdiction": "ica", "provenance": {"sources": [SOURCE_SHA]},
                    "input_restrictions": [{"kind": "source", "id": SOURCE_SHA, "label": [], "rights": []}], "available_to_decider": {"at": at + 1},
                })

            rate_pay = lambda u: {"type": "rate", "schedule": "sched", "component": "comp", "value": {"ccy": "USD", "mantissa": str(u), "scale": 4, "kind": "liq_volume", "basis_id": "BASE-BBL-60F-GSV"}}
            pb_id, pb_w = ingest_lf("prev-basis", "order", "ferc", {"type": "clause", "locator": "syn/prev", "text_sha256": SOURCE_SHA}, ps, pe)
            cb_id, cb_w = ingest_lf("curr-basis", "order", "ferc", {"type": "clause", "locator": "syn/curr", "text_sha256": SOURCE_SHA}, cs, ce)
            ingest_lf("prior-ceil", "index_ceiling", {"type": "transporter", "id": "C001060"}, rate_pay(10000), ps, pe)
            ingest_lf("prior-rate", "rate_component", {"type": "transporter", "id": "C001060"}, rate_pay(8000), ps, pe)
            ingest_lf("prop-rate", "rate_component", {"type": "transporter", "id": "C001060"}, rate_pay(8000), cs, ce)
            ingest_lf("idx-notice", "notice", "ferc", {"type": "clause", "locator": "syn/notice", "text_sha256": SOURCE_SHA}, cs, ce)

            def mk_basis(subj: str, lf_id: str, wit: str, s: int, e: int) -> dict[str, Any]:
                return {
                    "handoff": {
                        "world": WORLD, "movement": mk_mov(s, e), "disposition": {"type": "supported", "kind": "index"},
                        "evidence": [{"original_tag": "index", "source_vintage": "v1", "receipt": f"rcpt_{subj}", "receipt_digest": wit, "source_blake3": lf_id.removeprefix("lf_"), "locator": f"syn/{subj}/clause", "authority": {"fact": lf_id, "clause": "CLAUSE-basis", "status": "operative"}}],
                    },
                    "sources": [{"history_ref": subj, "interval": {"start": s, "end": e}}],
                }

            mk_pref = lambda subj, s, e: {"movement": mk_mov(s, e), "source": {"history_ref": subj, "interval": {"start": s, "end": e}}, "schedule": "sched", "component": "comp", "denominator": denom}
            ingest_w("admitted_movement_spec", "mov-a", {
                "basis": mk_basis("curr-basis", cb_id, cb_w, cs, ce),
                "seed": {"type": "indexed", "previous_basis": mk_basis("prev-basis", pb_id, pb_w, ps, pe), "prior_ceiling": mk_pref("prior-ceil", ps, pe), "prior_rate": mk_pref("prior-rate", ps, pe)},
                "proposed_rate": mk_pref("prop-rate", cs, ce),
                "notice": {"source": {"history_ref": "idx-notice", "interval": {"start": cs, "end": ce}}, "accession": "idx-notice", "version": "v1", "index_year": 2025, "multiplier_mantissa": "1100000", "multiplier_source_ref": "idx-notice/v1", "available_to_decider": {"at": m_adm}},
                "index_year": 2025, "reporting_utc_offset_seconds": 0, "available_to_decider": {"at": m_adm},
            })
            ingest_w("admitted_rollover_spec", "rol-2025", {
                "population": "syn-pop", "world": WORLD, "carrier": "C001060", "index_year": 2025, "reporting_utc_offset_seconds": 0,
                "anchors": [{"basis": mk_basis("prev-basis", pb_id, pb_w, ps, pe), "prior_ceiling": mk_pref("prior-ceil", ps, pe), "filed_rate": mk_pref("prior-rate", ps, pe)}],
                "available_to_decider": {"at": m_adm},
            })

            ex, mv_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["tariff", "ceiling", "run", "--movement-id", "mov-a", "--policy-id", "pol-1", "--cut-unix-secs", str(cut_ts)],
                "tariff.ceiling", {"movement_id": "mov-a", "policy_id": "pol-1", "cut_unix_secs": cut_ts}, None,
            )
            if ex != 0 or mv_env["data"]["comparison"] != "WithinCeiling" or mv_env["data"]["change"] != "Unchanged":
                raise RuntimeError(f"engine2 movement unexpected: rc={ex} env={mv_env}")
            ok_step("engine2.movement_live", ms, True, "accepted", exec_rec=exec_r)

            ex, rl_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["tariff", "ceiling", "run", "--rollover-id", "rol-2025", "--policy-id", "pol-1", "--cut-unix-secs", str(cut_ts), "--reconcile-movement-ids-json", '["mov-a"]'],
                "tariff.ceiling", {"rollover_id": "rol-2025", "policy_id": "pol-1", "cut_unix_secs": cut_ts, "reconcile_movement_ids": ["mov-a"]}, None,
            )
            if ex != 0 or rl_env["data"]["reconciled"]["declared_baseline"] != 1 or rl_env["data"]["reconciled"]["missing_at_boundary"] != 0:
                raise RuntimeError(f"engine3 rollover unexpected: rc={ex} env={rl_env}")
            ok_step("engine3.rollover_live", ms, True, "accepted", exec_rec=exec_r)

            # Engine 4: stamp.draft.prepare
            ingest_w("admitted_p700_rules", "p700-2025", {
                "filing_spec": {
                    "id": "fsp_form6_2025", "form": "6", "form_year": 2025, "rule_citation": "18 CFR 357.2",
                    "edition_date": "2025-01-01", "filer_test": "interstate oil carrier", "due_date_rule": "April 18",
                    "renderer_version": "0.1.0", "concept_map_version": "2025-v0", "concept_map_sha256": concept_sha,
                },
                "rules_version": "p700-v1", "construction": "cos-p700", "mapping_digest": map_dig,
                "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                "vintage_policy": {"type": "latest_as_known_at", "at": cut_ts}, "respondent": "C001060", "calendar_year": 2025, "reporting_utc_offset_seconds": 0,
                "bindings": [{"line": lc, "cell": {"respondent": "C001060", "form": "6", "period": {"start": a_start, "end": a_end}, "locator": {"type": "page_line", "page": "700", "line": lc, "column": "current-year"}}, "extraction": {"parser": "xbrl", "parser_version": "v1"}} for lc in P700_LINES],
                "available_to_decider": {"at": pub_ts},
            })
            stamp_key = f"fpline1:{WORLD}:stamp:C001060:p700-2025:FY2025:g0"
            stamp_argv = ["stamp", "draft", "prepare", "--rules-id", "p700-2025", "--policy-id", "pol-1", "--cut-unix-secs", str(cut_ts)]
            stamp_args = {"rules_id": "p700-2025", "policy_id": "pol-1", "cut_unix_secs": cut_ts}
            ex, st_env, _, exec_r, ms = cli.invoke(cred_path, stamp_argv, "stamp.draft.prepare", stamp_args, stamp_key)
            if ex != 0 or not str(st_env["data"]["draft_id"]).startswith("drf_") or st_env["data"]["cos_residual_minor"] != "0":
                raise RuntimeError(f"engine4 stamp unexpected: rc={ex} env={st_env}")
            draft_id = st_env["data"]["draft_id"]
            ok_step("engine4.stamp_prepare", ms, True, "accepted", exec_rec=exec_r)

            ex, rep_env, _, exec_r, ms = cli.invoke(cred_path, stamp_argv, "stamp.draft.prepare", stamp_args, stamp_key)
            if ex != 0 or rep_env["data"].get("already_prepared") is not True:
                raise RuntimeError(f"stamp replay unexpected: rc={ex} env={rep_env}")
            ok_step("engine4.stamp_replay", ms, True, "already_prepared", exec_rec=exec_r)

            ex, cf_env, _, exec_r, ms = cli.invoke(cred_path, stamp_argv + ["--audience", "public"], "stamp.draft.prepare", {**stamp_args, "audience": "public"}, stamp_key)
            if ex != 6 or cf_env["refusal"]["code"] != "FPLINE-REF-560":
                raise RuntimeError(f"stamp key conflict unexpected: rc={ex} env={cf_env}")
            ok_step("engine4.stamp_key_conflict", ms, True, "refused", exec_rec=exec_r, refusal={"code": "FPLINE-REF-560", "title": "KeyConflict"})

            # Observability: explain.id + lane.show (internal + public suppression) + replay.verify
            for tag, obj_id, exp_kind in [("drf", draft_id, "stamp_draft"), ("lf", neg_lf_id, "legal_fact"), ("ff", ff_l1_id, "filing_fact")]:
                ex, ex_env, _, exec_r, ms = cli.invoke(cred_path, ["explain", obj_id], "explain.id", {"id": obj_id}, None)
                if ex != 0 or ex_env["data"]["kind"] != exp_kind:
                    raise RuntimeError(f"explain {obj_id} failed: rc={ex} env={ex_env}")
                ex, ln_env, _, _, _ = cli.invoke(cred_path, ["lane", "show", obj_id], "lane.show", {"id": obj_id}, None)
                if ex != 0 or ln_env["data"]["projection"] != "visible" or ln_env["data"]["object_kind"] != exp_kind:
                    raise RuntimeError(f"lane.show {obj_id} failed: rc={ex} env={ln_env}")
                ex, lp_env, _, _, _ = cli.invoke(cred_path, ["lane", "show", obj_id, "--venue", "public"], "lane.show", {"id": obj_id, "venue": "public"}, None)
                if ex != 0 or lp_env["data"]["projection"] != "not_found":
                    raise RuntimeError(f"lane.show public {obj_id} failed: rc={ex} env={lp_env}")
                ok_step(f"observe.{tag}", ms, True, "accepted", exec_rec=exec_r)

            ex, rv_env, _, exec_r, ms = cli.invoke(cred_path, ["replay", "verify"], "replay.verify", {}, None)
            if ex != 0 or rv_env["data"]["verified"] is not True or rv_env["data"]["stamp_drafts_verified"] != 1 or rv_env["data"]["witness_records_verified"] < 18:
                raise RuntimeError(f"replay.verify unexpected: rc={ex} env={rv_env}")
            ok_step("replay.verify", ms, True, "accepted", exec_rec=exec_r)

            # SIGKILL restart + historical --as-of fingerprint determinism
            km._stop_daemon(proc, abrupt=True)
            proc = None
            t0 = time.monotonic()
            proc = km._start_daemon(fplined_bin, data_dir, sock_path, cred_path, owner_cred, ci_cred)
            ex, rc2_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "rev_cos", "--mapping-id", "map-2025", "--policy-id", "pol-1", "--as-of", rc_anchor, "--cut-unix-secs", str(cut_ts), "--disclosure-use-file", str(rev_use_file)],
                "ratebase.screen",
                {"recipe": "rev_cos", "mapping_id": "map-2025", "policy_id": "pol-1", "as_of": rc_anchor, "cut_unix_secs": cut_ts, "disclosure_use": rev_use_obj},
                None,
            )
            if ex != 0 or rc2_env["anchor"] != rc_anchor or rc2_env["data"]["fingerprint"] != rc_fp:
                raise RuntimeError(f"post-SIGKILL replay mismatch: rc={ex} env={rc2_env}")
            ok_step("restart.sigkill_as_of_determinism", (time.monotonic() - t0) * 1000.0, True, "accepted", exec_rec=exec_r)
        finally:
            km._stop_daemon(proc)

    summary = writer.finish_and_write(out_log)
    raw_log = Path(out_log).read_bytes()
    expected_bins = {"fplined": fplined_dig}
    if fpline_dig is not None:
        expected_bins["fpline"] = fpline_dig
    log_dig, trace_dig = tl.validate_log_bytes(
        raw_log,
        expected_bead="BD-091",
        expected_bin_digests=expected_bins,
        log_path=out_log,
    )
    out_summary = {
        "bead": "BD-091",
        "verdict": summary["verdict"],
        "steps_total": summary["steps_total"],
        "steps_pass": summary["steps_pass"],
        "steps_fail": summary["steps_fail"],
        "client_transport": "fpline-cli" if fpline_bin else "unix-socket-ndjson",
        "raw_log_digest": log_dig,
        "trace_digest": trace_dig,
    }
    print(json.dumps(out_summary, separators=(",", ":"), sort_keys=True))
    return 0 if summary["verdict"] == "PASS" else 1


def main() -> int:
    if len(sys.argv) != 5:
        print("usage: bd091_witness_cli.py <repo_root> <fplined_bin> <fpline_bin_or_empty> <out_log>", file=sys.stderr)
        return 2
    try:
        return run_suite(sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4])
    except Exception as exc:
        print(f"bd091_witness_cli: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
