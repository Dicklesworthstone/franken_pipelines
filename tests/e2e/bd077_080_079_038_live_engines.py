"""Real-binary two-process E2E harness for Wave-25 wired domain engines:
  1. BD-076: `fpline-ratebase::oracle::compare_workpaper` (exact tolerance match,
     structural mismatch rejection, and tampered-pin refusal).
  2. BD-077: `fpline-ratebase::lineage::Reconstruction::{project, compare_workpaper}`
     (independent filing reconstruction, exact_tie vs workpaper, always-Incomplete
     lineage_status + IdentityResolutionRequired, and tampered-pin refusal).
  3. BD-080: `fpline-regscreen::keystone::{reconcile_year, reconcile_panel}`
     (2020 LegacyDbf + 2021..2025 Xbrl 6-year panel within 1%, plus <6-year
     Incomplete refusal).
  4. BD-411/BD-084: `cross_schedule_fuel` Comparison C CER energy-basis
     (`project_for_with_cer` over 2024 daily GJ series + Form 2/3Q receipts).
  5. BD-079: `fpline-tariff::pct::screen_pct` (live MovementCeiling + Page 700
     line 9 earlier/later USD facts, below/above threshold + MissingFiledCost
     undecidable control).
  6. BD-038: `forecast.register --law-kind mixture` (`GaussianMixture` commit +
     resolve with mixture CRPS).
  7. BD-039: `ratebase.screen --recipe forecast_score` (`CdfGrid::crps` certified
     vs uncertified `FPLINE-REF-617`, `contrast_scores` withheld vs winner +
     `skill_score`, `empirical_climatology` + `is_clairvoyant_leak_flagged` +
     `evaluate_arm_refusals`).
  8. BD-048/BD-096: `question.run` + newly wired read/compute verbs, daemon
     restart `--as-of` determinism, and final `replay.verify`.
  9. BD-288: synthetic source workbooks through candidate comparison,
     Form 6 identity history and the numeric-only evidence trace.
  10. BD-073: freeze the explained operator link in Coupon and reject a
      numeric-only disclosure as insufficient for blind issuer review.
"""

from __future__ import annotations

import calendar
from copy import deepcopy
from fractions import Fraction
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import time
from datetime import date, datetime, timedelta, timezone
from pathlib import Path
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
PRINCIPAL = "operator-local"
DAY = 86_400
FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd077.080.079.038.live_engines_fault_lib.v1")


def _b3_hex(data: bytes) -> str:
    return tl.blake3_bytes(data).split(":", 1)[1]


def _h(label: str) -> str:
    return _b3_hex(label.encode("utf-8"))


def _sha(label: str) -> str:
    return hashlib.sha256(label.encode("utf-8")).hexdigest()


def _unix(y: int, m: int, d: int) -> int:
    return int(datetime(y, m, d, 0, 0, 0, tzinfo=timezone.utc).timestamp())


def _refusal_obj(env: dict[str, Any]) -> dict[str, str] | None:
    r = env.get("refusal")
    if isinstance(r, dict) and r.get("code") and r.get("title"):
        return {"code": str(r["code"]), "title": str(r["title"])}
    return None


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


def _bbl_basis(src_dig: str) -> dict[str, Any]:
    return {
        "id": "BASE-BBL-60F-GSV",
        "unit": "bbl",
        "definition": "liquid",
        "liq_basis": "gsv_60f",
        "source_ref": "API-MPMS-60F-BBL",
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
    rcpt: str, sha: str, locator: str, vintage: str, pub_u: int, avail_u: int, terms: str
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


def _company_answer(rc: int, envelope: dict[str, Any], anchor: str) -> dict[str, Any]:
    """Project Q-DATA-06 onto stable fields and verify the run-specific links."""
    data = envelope.get("data") or {}
    cut = data.get("cut") or {}

    def digest(value: Any) -> bool:
        return (isinstance(value, str) and len(value) == 64 and value != "0" * 64
                and all(ch in "0123456789abcdef" for ch in value))

    def side(item: dict[str, Any]) -> dict[str, Any]:
        join = item.get("decision_join") or {}
        links = join.get("link_ids") or []
        candidates = item.get("candidates") or []
        return {
            "scheme": item.get("scheme"), "identifier": item.get("identifier"),
            "kind": join.get("entity_kind"), "company": join.get("entity_id"),
            "confidence": join.get("confidence"),
            "bound": (len(links) == len(candidates) == 1 and digest(links[0])
                      and digest(join.get("fingerprint")) and digest(item.get("view_fingerprint"))
                      and candidates[0].get("link_id") == links[0]
                      and candidates[0].get("entity_id") == join.get("entity_id")
                      and candidates[0].get("state") == "known"
                      and candidates[0].get("confidence_exact") == 1.0),
        }

    left, right = data.get("left") or {}, data.get("right") or {}
    return {
        "rc": rc, "event": envelope.get("event"), "history": data.get("history_id"),
        "same": data.get("same_company"), "decision": cut.get("at"), "valid": data.get("valid_at_unix_secs"),
        "anchor_bound": cut.get("anchor") == anchor == envelope.get("anchor"),
        "digest_bound": digest(data.get("comparison_digest")),
        "independent_links": ((left.get("decision_join") or {}).get("link_ids")
                              != (right.get("decision_join") or {}).get("link_ids")),
        "left": side(left), "right": side(right),
    }


def _identity_question_matches(env: dict[str, Any], direct: dict[str, Any],
                               explained: dict[str, Any], *, numeric: bool) -> bool:
    """Check each winning link against the two direct history reads."""
    pair = direct.get("data") or {}
    anchor = direct.get("anchor")
    data = env.get("data") or {}
    trace = data.get("steps") or []
    if not (
        env.get("event") == "result" and anchor and env.get("anchor") == anchor == data.get("pinned_anchor")
        and data.get("question_id") == "Q-DATA-06" and data.get("authority_unchanged") is True
        and data.get("next_action") is None and data.get("answered_by_expected_refusal") is False
        and data.get("company_id") == "C000101" and data.get("opid") == "47"
        and data.get("same_company") is pair.get("same_company") is True
        and data.get("join_floor") == pair.get("join_floor") == 0.98 and data.get("steps_executed") == 3
        and all(data.get(k) == pair[k] for k in ("comparison_digest", "cut", "history_id", "valid_at_unix_secs"))
        and [s.get("verb") for s in trace] == ["alignment.xwalk.get", "alignment.xwalk.explain", "alignment.xwalk.explain"]
        and all(s.get("ok") is True and (s.get("envelope") or {}).get("anchor") == anchor for s in trace)
        and trace[0]["envelope"].get("data") == pair
    ):
        return False
    for step, side, key in zip(trace[1:], ("left", "right"), ("cid_join", "opid_join")):
        detail = step["envelope"].get("data") or {}
        joined = pair[side]["decision_join"]
        decision = detail.get("decision_join") or {}
        selected = [c for c in detail.get("candidates", []) if c.get("link_id") in joined["link_ids"]]
        evidence = {e["evidence_id"] for e in detail.get("evidence", [])}
        if not (
            data.get(key) == joined and detail.get("cut") == pair["cut"]
            and detail.get("cut_anchor_id") == anchor
            and detail.get("history_id") == pair["history_id"]
            and detail.get("valid_at_unix_secs") == pair["valid_at_unix_secs"]
            and all(detail.get(k) == pair[side][k] for k in ("scheme", "identifier"))
            and all(decision.get(k) == joined[k] for k in ("entity_kind", "entity_id", "link_ids", "confidence"))
            and len(selected) == 1 and selected[0].get("evidence_ids")
            and set(selected[0]["evidence_ids"]) <= evidence
            and (not numeric or detail.get("untrusted") == [])
        ):
            return False
    # The direct explanation did not request a decision join.
    opid = trace[-1]["envelope"]["data"]
    return ({k: v for k, v in opid.items() if k != "decision_join"} == explained
            and (not numeric or "https://example.org" not in str(env)))


def _identity_sources(path: Path, terms: str, valid: dict[str, int], available: int):
    """Exercise the offline reader on synthetic inputs. Keep issuer authority separate."""
    repo_root = Path(__file__).resolve().parents[2]
    sys.path.insert(0, str(repo_root / "crates/fpline-crosswalk/tests"))
    import test_identity_sources as inputs

    rows = deepcopy(inputs.ROWS)
    rows["opid"][0][0] = 47
    for row in rows["county"]:
        if row[2] == 1:
            row[2] = 47
    blobs, manifest, review = inputs.setup_sources(rows, terms_pin=terms)
    manifest["vintage"] = "2024"
    for item in manifest["sources"].values():
        item.update(valid=valid, available_at=available)
        item["raw"]["retrieved_at_unix"] = available
    raw = manifest["sources"]["opid"]["raw"]
    raw["locator"] = raw["locator"].replace("2026-10", "2025-04")
    blobs["registry"] = blobs["registry"].replace(b"2026-10", b"2025-04")
    manifest["registry_sha256"] = hashlib.sha256(blobs["registry"]).hexdigest()
    review.update(reviewed_at=available + DAY, manifest_terms_sha256=terms, review_terms_sha256=terms)
    request = inputs.comparison([47])
    request["query"]["valid"] = valid
    path.mkdir()
    query = path / "query.json"
    query.write_text(json.dumps(request), encoding="utf-8")
    argv = inputs.write_inputs(path, blobs, manifest, review) + ["--cut", str(available + DAY), "--sequence", "3"]

    def read_output(mode: str, selector: str):
        data = subprocess.check_output([*argv, mode, selector], timeout=20)
        try:
            return json.loads(data)
        except (UnicodeError, json.JSONDecodeError) as error:
            raise ValueError(f"invalid JSON from the identity reader {mode}") from error

    evidence = read_output("--evidence", "opid:2:opid")
    candidates = read_output("--candidates", str(query))

    # Derive the expected trace independently of the reader's returned digests.
    expected = {k: hashlib.sha256((path / k).read_bytes()).hexdigest()
                for k in ("opid", "county", "eia", "manifest", "review")}
    expected["content"] = raw["cas_root"]
    schema = {"table": "Records", "header_row": 1, "format": "xlsx", "role": "opid",
              "columns": inputs.COLUMNS["opid"], "parser": "fpline.identity-sources", "version": "1"}
    schema_bytes = (json.dumps(schema, sort_keys=True, separators=(",", ":")) + "\n").encode()
    expected["schema"] = hashlib.sha256(schema_bytes).hexdigest()
    return evidence, candidates, expected


def _audit_draw(inputs: Path, record: dict, trace: dict, link: str, cut: int, *, numeric: bool):
    """Exercise the real Coupon intake without manufacturing an audit label."""
    repo = Path(__file__).resolve().parents[2]
    panel = {"schema": "fpline.crosswalk-panel/1", "builder": "w25-builder", "reviewer": "w25-reviewer",
             "history_id": "f6-respondents", "cut": trace["cut"], "manifest": record["manifest"],
             "seed": _sha("w25.sample"), "sample_size": 100,
             "links": [{"cid": "C000101", "link_id": link, "explain": trace}]}
    panel_file = inputs / ("numeric-panel" if numeric else "review-panel")
    panel_file.write_text(json.dumps(panel), encoding="utf-8")
    reader = repo / "crates/fpline-coupon/tools/audit_crosswalk.py"
    options = ["--cut", str(cut), "--sequence", "3", "--panel", str(panel_file),
               "--panel-sha256", hashlib.sha256(panel_file.read_bytes()).hexdigest(),
               "--review-sha256", record["manifest"]["review_source"]]
    for key in ("manifest", "review", "registry", "opid", "county", "eia"):
        options.extend(["--" + key, str(inputs / key)])
    proc = subprocess.run([sys.executable, "-I", "-B", str(reader), "draw", *options],
                          capture_output=True, timeout=20)
    if numeric:
        return proc.returncode == 1 and not proc.stdout and proc.stderr.startswith(b"FPLINE-REF-344:")
    if proc.returncode:
        raise RuntimeError("Coupon rejected synthetic issuer evidence: " + proc.stderr.decode()[:180])
    try:
        draw = json.loads(proc.stdout)
    except (UnicodeError, json.JSONDecodeError) as error:
        raise ValueError("invalid Coupon draw") from error
    row, = draw["sample"]
    issuer, = row["review"]["issuers"]
    return (draw["sampled"] == draw["population"] == 1 and draw["requested"] == 100
            and row["link_id"] == link and row["confidence"] == "1/1" and row["decile"] == 9
            and row["state"] == "known" and row["review"]["identifier"] == "47"
            and issuer["source_sha256"] == record["raw_sha256"] and issuer["row"] == "2"
            and issuer["column"] == "A" and issuer["table"] == "Records")


def _run_suite(repo_root: Path, out_log: Path, fplined_bin: str, fpline_bin: str) -> dict[str, Any]:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries" / "gates.toml"))
    questions_dig = tl.blake3_file(str(repo_root / "registries" / "questions.toml"))
    script_path = repo_root / "tests" / "e2e" / "bd077_080_079_038_live_engines"
    py_dig = tl.blake3_file(os.path.abspath(__file__))
    git_label, commit_dig = tl.commit_digest(str(repo_root), [lock_dig, reg_dig, questions_dig, fplined_dig, py_dig])

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": py_dig,
        "identity_fixture": tl.blake3_file(str(repo_root / "crates/fpline-crosswalk/tests/test_identity_sources.py")),
        "identity_reader": tl.blake3_file(str(repo_root / "crates/fpline-crosswalk/tools/read_identity_sources.py")),
        "crosswalk_audit": tl.blake3_file(str(repo_root / "crates/fpline-coupon/tools/audit_crosswalk.py")),
        "workbook_reader": tl.blake3_file(str(repo_root / "crates/fpline-ratebase/tools/read_rm26_workpaper.py")),
        "mutation_library": FAULT_LIB_DIGEST,
        "registry": reg_dig,
        "question_registry": questions_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-077",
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
        spec: str = "BD-077",
    ) -> None:
        reason = None if cond else (why or f"{step_id} failed")[:500]
        if not cond:
            sys.stderr.write(f"FAIL {step_id}: {reason}\n")
        writer.emit(
            step=step_id,
            inputs={},
            expected={"t": "bool", "v": True, "src": f"spec:{spec}"},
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

    with tempfile.TemporaryDirectory(prefix="fpl_w25_", dir=_short_tmp_parent()) as td:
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

            def wfile(name: str, obj: Any) -> Path:
                p = files_dir / f"{name}.json"
                p.write_text(json.dumps(obj, separators=(",", ":")), encoding="utf-8")
                return p

            def make_use(
                venue_name: str,
                sources: list[str],
                terms: str,
                field_map: dict[str, list[str]] | None = None,
            ) -> tuple[dict[str, Any], Path]:
                entries: list[dict[str, Any]] = []
                for item in _rights_list(sources, terms):
                    entry: dict[str, Any] = dict(item)
                    if field_map and item["source"] in field_map:
                        entry["fields"] = field_map[item["source"]]
                    entries.append(entry)
                obj = {
                    "venue": {"type": "internal", "name": venue_name},
                    "form": "typed_value",
                    "sources": entries,
                }
                return obj, wfile(f"use_{venue_name}", obj)

            def ingest_w(kind: str, subj: str, payload: dict[str, Any]) -> dict[str, Any]:
                pf = wfile(f"w_{subj}", payload)
                key = f"fpline1:{WORLD}:raw:w25:{subj}:NT:g0"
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

            # Shared digests, dates, and disclosure policy
            terms_dig = _h("w25.terms.public")
            obs_pol = _h("w25.obs.policy")
            basis_dth_src = _h("w25.basis.dth")
            basis_bbl_src = _h("w25.basis.bbl")
            basis_bm_src = _h("w25.basis.bm")
            wp_book_sha = _sha("w25.wp.xlsx")
            wp_map_dig = _h("w25.wp.map")
            wp_excl_dig = _h("w25.wp.excl")
            oracle_manifest_dig = _h("w25.oracle.manifest")
            oracle_tol_reg_dig = _h("w25.oracle.tol.registry")
            lin_fil_sha = _sha("w25.lineage.f6.filings")
            lin_ppi_dig = _h("w25.lineage.ppi")
            lin_q_dig = _h("w25.lineage.quantiles")
            lin_elig_dig = _h("w25.lineage.elig")
            ks_map_sha = _sha("w25.ks.mapping")
            ks_cer_sha = _sha("w25.ks.cer.csv")
            ks_fil_sha = _sha("w25.ks.f6.filings")
            cer_map_sha = _sha("w25.cer.fuel.map")
            cer_tol_sha = _sha("w25.cer.fuel.tol")
            cer_ann_sha = _sha("w25.cer.fuel.ann")
            cer_q_sha = _sha("w25.cer.fuel.qtr")
            cer_series_sha = _sha("w25.cer.daily.csv")
            cer_heat_sha = _sha("w25.cer.heat.factor")
            pct_src_sha = _sha("w25.tariff.pct.source")
            pct_map_dig = _h("w25.tariff.pct.map")

            wp_sources = [wp_book_sha, wp_map_dig, basis_bm_src, wp_excl_dig, oracle_manifest_dig, oracle_tol_reg_dig]
            lin_sources = [lin_fil_sha, lin_ppi_dig, lin_q_dig, lin_elig_dig, basis_bm_src, wp_book_sha, wp_map_dig, wp_excl_dig]
            ks_sources = [ks_map_sha, ks_cer_sha, ks_fil_sha, basis_bbl_src]
            cer_sources = [cer_map_sha, cer_tol_sha, cer_ann_sha, cer_q_sha, cer_series_sha, cer_heat_sha, basis_dth_src]
            pct_sources = [pct_src_sha, pct_map_dig, basis_bbl_src]
            p24_s, p24_e = _unix(2024, 1, 1), _unix(2025, 1, 1)
            lin_avail = _unix(2025, 4, 21)
            opid_valid = {"start": p24_s, "end": p24_e}
            opid_record, candidates, expected = _identity_sources(
                files_dir / "identity", terms_dig, opid_valid, lin_avail)
            opid_raw, opid_schema, opid_table = expected["opid"], expected["schema"], expected["content"]
            opid_manifest, opid_review = expected["manifest"], expected["review"]
            opid_sources = [opid_raw, opid_schema, opid_table, opid_manifest, opid_review]
            all_sources = [*wp_sources, *lin_sources, *ks_sources, *cer_sources, *pct_sources, *opid_sources]

            cut_unix = _unix(2026, 8, 1)
            venues_all = [
                {"type": "internal", "name": "internal-workpaper-kahn"},
                {"type": "internal", "name": "internal-lineage-kahn"},
                {"type": "internal", "name": "internal-crosswalk"},
                {"type": "internal", "name": "internal-keystone-filing"},
                {"type": "internal", "name": "internal-cross-schedule-fuel"},
                {"type": "internal", "name": "internal-tariff-pct"},
            ]

            policy_w25 = {
                "epoch": 1,
                "worlds": [{"world": WORLD, "label": []}],
                "entitlements": [{
                    "id": "ent-w25-op",
                    "principal": PRINCIPAL,
                    "world": WORLD,
                    "compartments": ["internal"],
                    "purposes": ["analysis"],
                    "access": "content",
                    "validity": {"start": 0, "end": 4_000_000_000},
                }],
                "rights": [
                    {
                        "id": f"rg-w25-{idx}",
                        "source": src,
                        "terms": terms_dig,
                        "world": WORLD,
                        "recipients": [PRINCIPAL],
                        "purposes": ["analysis"],
                        "venues": venues_all,
                        "forms": ["typed_value", "free_text"],
                        "fields": ["cer.gas.series", "cer.comparison.explanation"],
                        "validity": {"start": 0, "end": 4_000_000_000},
                    }
                    for idx, src in enumerate(dict.fromkeys(all_sources))
                ],
            }
            ingest_w("admitted_disclosure_policy", "pol-w25", policy_w25)
            numeric_only = deepcopy(policy_w25)
            for grant in numeric_only["rights"]:
                grant["forms"] = ["typed_value"]
            ingest_w("admitted_disclosure_policy", "pol-w25-numeric", numeric_only)

            use_wp, use_wp_f = make_use("internal-workpaper-kahn", wp_sources, terms_dig)
            use_lin, use_lin_f = make_use("internal-lineage-kahn", lin_sources, terms_dig)
            use_pair, use_pair_f = make_use("internal-crosswalk", [lin_fil_sha, *opid_sources], terms_dig)
            use_ks, use_ks_f = make_use("internal-keystone-filing", ks_sources, terms_dig)
            use_cer, use_cer_f = make_use(
                "internal-cross-schedule-fuel",
                cer_sources,
                terms_dig,
                field_map={cer_series_sha: ["cer.gas.series"], cer_heat_sha: ["cer.gas.series"]},
            )
            use_pct, use_pct_f = make_use("internal-tariff-pct", pct_sources, terms_dig)

            candidate_file = wfile("identity-candidates", candidates)
            ex, screened, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "crosswalk_candidates",
                 "--crosswalk-file", str(candidate_file)],
                "ratebase.screen", {"recipe": "crosswalk_candidates",
                                    "crosswalk_json": candidate_file.read_text(encoding="utf-8")}, None,
            )
            pairs = (screened.get("data") or {}).get("pairs", [])
            candidate = pairs[0] if len(pairs) == 1 else {}
            expected_overlap = tl.capture_typed_value({
                "rc": 0, "count": 1, "candidate": "opid-47", "states": "agree",
                "detail": {"kind": "set_overlap", "scheme": "usps", "intersection": 2,
                           "union": 3, "jaccard": "2/3"},
            })
            observed_overlap = tl.capture_typed_value({
                "rc": ex, "count": len(pairs), "candidate": candidate.get("candidate_id"),
                "states": candidate.get("comparisons", {}).get("states"),
                "detail": candidate.get("details", {}).get("states"),
            })
            overlap_ok = expected_overlap == observed_overlap
            writer.emit(
                step="w25.identity_source_overlap",
                inputs={k: "sha256:" + expected[k] for k in ("opid", "county", "eia", "manifest", "review")},
                expected=dict(expected_overlap, src="spec:BD-288"), observed=observed_overlap, cmp_op="eq",
                verdict="PASS" if overlap_ok else "FAIL", decision="accepted",
                reason=None if overlap_ok else "Synthetic operator footprint differs from the two-state overlap",
                refusal=None, fault=None, exec_rec=exec_r, elapsed_ms=ms,
            )

            def ingest_f_act(subj: str, cid: str, fid: str, p_s: int, p_e: int, pub: int, src: str, jur: str = "ica") -> None:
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
                    "jurisdiction": jur,
                    "provenance": {"sources": [src]},
                    "input_restrictions": [{"kind": "source", "id": src, "label": [], "rights": _rights_list([src], terms_dig)}],
                    "confidentiality": [],
                    "rights": _rights_list([src], terms_dig),
                    "available_to_decider": {"at": pub},
                })

            # ==================================================================
            # 1. BD-076: Workpaper + KahnOracle::compare_workpaper
            # ==================================================================
            bm_basis = _bm_basis(basis_bm_src)
            wp_pub = _unix(2025, 11, 1)
            wp_avail = _unix(2025, 11, 2)
            kahn_rows = [
                ("C000101", 1000000, 1200000, 100000, 100000),
                ("C000102", 2000000, 2300000, 200000, 200000),
                ("C000103", 3000000, 3600000, 300000, 300000),
            ]
            ingest_w("admitted_ratebase_workpaper", "wp-w25", {
                "world": WORLD,
                "source_sha256": wp_book_sha,
                "accession": "20251101-3001",
                "vintage": "rm26-6-w25",
                "publication_time": {"at": wp_pub},
                "mapping_digest": wp_map_dig,
                "base_year": 2019,
                "end_year": 2024,
                "declared_cids": [r[0] for r in kahn_rows] + ["C000199"],
                "rows": [
                    {
                        "cid": {"sheet": "Data", "a1": f"A{i + 2}", "raw": cid},
                        "disposition": {
                            "type": "eligible",
                            "base": {
                                "year": 2019,
                                "cost": {"sheet": "Data", "a1": f"B{i + 2}", "raw": str(bc_v)},
                                "currency": "USD",
                                "barrel_miles": {"sheet": "Data", "a1": f"C{i + 2}", "raw": str(bbm_v)},
                                "barrel_mile_basis": bm_basis,
                            },
                            "end": {
                                "year": 2024,
                                "cost": {"sheet": "Data", "a1": f"D{i + 2}", "raw": str(ec_v)},
                                "currency": "USD",
                                "barrel_miles": {"sheet": "Data", "a1": f"E{i + 2}", "raw": str(ebm_v)},
                                "barrel_mile_basis": bm_basis,
                            },
                        },
                    }
                    for i, (cid, bc_v, ec_v, bbm_v, ebm_v) in enumerate(kahn_rows)
                ] + [{
                    "cid": {"sheet": "Data", "a1": "A5", "raw": "C000199"},
                    "disposition": {
                        "type": "excluded",
                        "reason": {"sheet": "Data", "a1": "F5", "raw": "missing_2019"},
                        "evidence": [{"type": "exclusion", "digest": wp_excl_dig}],
                    },
                }],
                "ppi": {
                    "series": {"sheet": "PPI", "a1": "A1", "raw": "WPUSOP3000"},
                    "base_year": 2019,
                    "end_year": 2024,
                    "base": {"sheet": "PPI", "a1": "B2", "raw": "200"},
                    "end": {"sheet": "PPI", "a1": "B3", "raw": "220"},
                },
                "quantiles": {
                    "convention": "type7",
                    "lower_formula": {"sheet": "Summary", "a1": "B10", "raw": "=PERCENTILE.INC(G2:G4,0.1)"},
                    "upper_formula": {"sheet": "Summary", "a1": "B11", "raw": "=PERCENTILE.INC(G2:G4,0.9)"},
                },
                "sources": [
                    {"source": {"type": "workbook", "digest": wp_book_sha}, "available_to_decider": {"at": wp_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([wp_book_sha], terms_dig)}},
                    {"source": {"type": "mapping", "digest": wp_map_dig}, "available_to_decider": {"at": wp_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([wp_map_dig], terms_dig)}},
                    {"source": {"type": "basis", "digest": basis_bm_src}, "available_to_decider": {"at": wp_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([basis_bm_src], terms_dig)}},
                    {"source": {"type": "exclusion", "digest": wp_excl_dig}, "available_to_decider": {"at": wp_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([wp_excl_dig], terms_dig)}},
                ],
                "available_to_decider": {"at": wp_avail},
                "admission_restrictions": {"label": [], "rights": _rights_list([wp_book_sha], terms_dig)},
            })

            # Probe workpaper first to get exact content_digest and differential_pp
            ex, wp_probe, _, _, _ = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "workpaper_kahn", "--mapping-id", "wp-w25", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_wp_f)],
                "ratebase.screen",
                {"recipe": "workpaper_kahn", "mapping_id": "wp-w25", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_wp},
                None,
            )
            if ex != 0 or wp_probe.get("event") != "result":
                raise RuntimeError(f"workpaper probe failed: rc={ex} env={wp_probe}")
            wp_diff_pp = wp_probe["data"]["differential_pp"]
            wp_diff_frac = Fraction(wp_diff_pp)
            wp_diff_rat = f"{wp_diff_frac.numerator}/{wp_diff_frac.denominator}"

            def mk_oracle_payload(oid: str, retained: list[str], expected_pin: str | None = None) -> dict[str, Any]:
                d: dict[str, Any] = {
                    "id": oid,
                    "world": WORLD,
                    "manifest_source": oracle_manifest_dig,
                    "workpaper_source_sha256": wp_book_sha,
                    "expected_rows": [
                        {"cid": c, "base_cost": str(bc_v), "end_cost": str(ec_v), "base_barrel_miles": str(bbm_v), "end_barrel_miles": str(ebm_v)}
                        for c, bc_v, ec_v, bbm_v, ebm_v in kahn_rows
                    ],
                    "ppi_base": "200",
                    "ppi_end": "220",
                    "quantile_convention": "type7",
                    "retained_cids": retained,
                    "expected_pp": wp_diff_rat,
                    "tolerance": {"id": "TOL-KAHN-01", "value": "1/1000000000", "registry_digest": oracle_tol_reg_dig},
                    "answer_worksheet": "Summary",
                    "answer_cell": "B15",
                    "available_to_decider": {"at": wp_avail},
                    "admission_restrictions": {"label": [], "rights": _rights_list([oracle_manifest_dig, oracle_tol_reg_dig, wp_book_sha], terms_dig)},
                }
                if expected_pin is not None:
                    d["expected_pin"] = expected_pin
                return d

            ingest_w("admitted_kahn_oracle", "ko-match", mk_oracle_payload("oracle.kahn.match", ["C000101", "C000103"]))
            ingest_w("admitted_kahn_oracle", "ko-mismatch", mk_oracle_payload("oracle.kahn.mismatch", ["C000101", "C000102", "C000103"]))
            ingest_w("admitted_kahn_oracle", "ko-badpin", mk_oracle_payload("oracle.kahn.badpin", ["C000101", "C000103"], _h("wrong.oracle.pin")))

            ex, ko_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "workpaper_kahn", "--mapping-id", "wp-w25", "--oracle-id", "ko-match", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_wp_f)],
                "ratebase.screen",
                {"recipe": "workpaper_kahn", "mapping_id": "wp-w25", "oracle_id": "ko-match", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_wp},
                None,
            )
            ko_d = ko_env.get("data", {})
            oc = ko_d.get("oracle_conformance") or {}
            ko_ok = (
                ex == 0
                and ko_d.get("engine") == "fpline-ratebase::oracle::compare_workpaper"
                and oc.get("verdict") == "within_tolerance"
                and oc.get("structural_mismatch_count") == 0
                and isinstance(oc.get("numeric"), dict)
                and oc["numeric"].get("within_tolerance") is True
            )
            emit_step("w25.kahn_oracle_within_tolerance", ms, ko_ok, "accepted", why=None if ko_ok else f"unexpected oracle match: rc={ex} env={ko_env}", exec_rec=exec_r)

            ex, kom_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "workpaper_kahn", "--mapping-id", "wp-w25", "--oracle-id", "ko-mismatch", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_wp_f)],
                "ratebase.screen",
                {"recipe": "workpaper_kahn", "mapping_id": "wp-w25", "oracle_id": "ko-mismatch", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_wp},
                None,
            )
            ocm = (kom_env.get("data") or {}).get("oracle_conformance") or {}
            kom_ok = ex == 0 and ocm.get("verdict") == "structural_mismatch" and ocm.get("structural_mismatch_count", 0) >= 1 and ocm.get("numeric") is None
            emit_step("w25.kahn_oracle_structural_mismatch", ms, kom_ok, "accepted", why=None if kom_ok else f"unexpected oracle mismatch: rc={ex} env={kom_env}", exec_rec=exec_r)

            ex, kbp_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "workpaper_kahn", "--mapping-id", "wp-w25", "--oracle-id", "ko-badpin", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_wp_f)],
                "ratebase.screen",
                {"recipe": "workpaper_kahn", "mapping_id": "wp-w25", "oracle_id": "ko-badpin", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_wp},
                None,
            )
            kbp_ok = ex != 0 and kbp_env.get("event") == "refusal"
            emit_step("w25.kahn_oracle_pin_mismatch_refused", ms, kbp_ok, "refused", why=None if kbp_ok else f"expected pin refusal: rc={ex} env={kbp_env}", exec_rec=exec_r, refusal=_refusal_obj(kbp_env))

            # ==================================================================
            # 2. BD-077: Lineage Reconstruction + compare_workpaper
            # ==================================================================
            p19_s, p19_e = _unix(2019, 1, 1), _unix(2020, 1, 1)
            lin_pub = _unix(2025, 4, 20)
            lin_ext = {"parser": "xbrl", "parser_version": "v1"}
            lin_pol = {"type": "latest_as_known_at", "at": cut_unix}
            lin_scope = {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol}

            lin_selections: list[dict[str, Any]] = []
            lin_plan_rows: list[dict[str, Any]] = []
            for cid, bc_v, ec_v, bbm_v, ebm_v in kahn_rows:
                act19 = f"act-lin-{cid}-2019"
                act24 = f"act-lin-{cid}-2024"
                fid19 = f"fil-f6-{cid}-2019"
                fid24 = f"fil-f6-{cid}-2024"
                ingest_f_act(act19, cid, fid19, p19_s, p19_e, lin_pub, lin_fil_sha)
                ingest_f_act(act24, cid, fid24, p24_s, p24_e, lin_pub, lin_fil_sha)
                ops_list: list[dict[str, Any]] = []
                for op_name, yr, ps, pe, fid, act_s, line_no, is_cost, val_i in [
                    ("base_cost", 2019, p19_s, p19_e, fid19, act19, "9", True, bc_v),
                    ("end_cost", 2024, p24_s, p24_e, fid24, act24, "9", True, ec_v),
                    ("base_barrel_miles", 2019, p19_s, p19_e, fid19, act19, "12", False, bbm_v),
                    ("end_barrel_miles", 2024, p24_s, p24_e, fid24, act24, "12", False, ebm_v),
                ]:
                    subj = f"ff-lin-{cid}-{op_name}"
                    cell = {
                        "respondent": {"cid": cid},
                        "form": "6",
                        "period": {"start": ps, "end": pe},
                        "locator": {"type": "page_line", "page": "700", "line": line_no, "column": "current-year"},
                    }
                    fval = (
                        {"type": "money", "ccy": "USD", "minor": str(val_i * 100), "source_scale": 2, "reporting_scale": 2}
                        if is_cost
                        else {
                            "type": "quantity",
                            "kind": "volume_distance",
                            "mantissa": str(val_i),
                            "scale": 0,
                            "source_scale": 0,
                            "reporting_scale": 0,
                            "basis": bm_basis,
                        }
                    )
                    ff_env = ingest_w("admitted_filing_fact", subj, {
                        "scope_tag": "w25-lin",
                        "world": WORLD,
                        "key": {"cell": cell, "vintage": "originally_filed"},
                        "filing_id": fid,
                        "filing_act_ref": act_s,
                        "value": fval,
                        "publication_time": {"at": lin_pub},
                        "raw_token": str(val_i),
                        "source_sha256": lin_fil_sha,
                        "extraction": lin_ext,
                        "confidentiality": [],
                        "rights": _rights_list([lin_fil_sha], terms_dig),
                        "source_restrictions": {"label": [], "rights": _rights_list([lin_fil_sha], terms_dig)},
                        "available_to_decider": {"at": lin_avail},
                        "admission_restrictions": {"label": [], "rights": _rights_list([lin_fil_sha], terms_dig)},
                    })
                    ff_id = ff_env["data"]["canonical_id"]
                    lin_selections.append({
                        "binding": {"cell": cell, "extraction": lin_ext, "source_sha256s": [lin_fil_sha]},
                        "vintage_policy": lin_pol,
                    })
                    ops_list.append({
                        "operand": op_name,
                        "initial": {
                            "fact_id": ff_id,
                            "key": {"cell": cell, "vintage": "originally_filed"},
                            "filing_id": fid,
                            "publication_time": {"at": lin_pub},
                            "source": "src-f6-filings",
                            "extraction": lin_ext,
                            "policy": lin_pol,
                            "lexical_scale": 2 if is_cost else 0,
                            "source_scale": 2 if is_cost else 0,
                            "reporting_scale": 2 if is_cost else 0,
                        },
                        "transforms": [],
                    })
                lin_plan_rows.append({
                    "cid": cid,
                    "disposition": {"type": "eligible", "authority": "src-elig", "operands": ops_list},
                })
            lin_plan_rows.append({
                "cid": "C000199",
                "disposition": {"type": "excluded", "authority": "src-elig", "reason": "missing-2019"},
            })

            # Exercise the actual admitted filing selections. Later plan admissions
            # advance CELL-FIL beyond the original evidence and link coordinates.
            def admission(*sources: str) -> dict[str, Any]:
                return {"available_to_decider": {"at": lin_avail + DAY},
                        "admission_restrictions": {"label": [], "rights": _rights_list(list(sources), terms_dig)}}

            history_id = "f6-respondents"
            history = {
                "scope": lin_scope, "scope_tag": "w25-lin",
                "vintage_policy": {"type": "latest_as_known_at", "at": lin_avail},
                "companies": [], "respondents": [], "links": [], "evidence": [],
            }

            def company_id(n: int) -> str:
                return f"11111111-1111-4111-8111-{n:012d}"

            for i, (cid, *_) in enumerate(kahn_rows):
                for j, (start, end) in enumerate([(p19_s, p19_e), (p24_s, p24_e)]):
                    binding = dict(lin_selections[4 * i + j]["binding"],
                                   require_fact=lin_plan_rows[i]["disposition"]["operands"][j]["initial"]["fact_id"])
                    owners = [[1], [2], [3]] if j == 0 else [[1], [4], [3, 5]]
                    for owner in owners[i]:
                        ref = f"filing-{cid}-{j}-{owner}"
                        entity = {"entity_kind": "company", "entity_id": company_id(owner)}
                        common = {"valid": {"start": start, "end": end}, "evidence_refs": [ref], **admission(lin_fil_sha)}
                        history["evidence"].append({
                            "type": "filing", "ref_id": ref, "binding": binding, **entity,
                            "source_url": f"https://example.org/form6/{cid}/{j}", "retrieved_at_unix": lin_avail,
                        })
                        history["companies"].append({
                            "id": company_id(owner), "legal_name": f"Pipe {owner}", "aliases": [],
                            "kind": "pipeline_company", **common,
                        })
                        history["respondents"].append({
                            "cid": cid, "company_id": company_id(owner), "forms": ["6"], **common,
                        })
                        history["links"].append({
                            "ref_id": f"link-{ref}", "scheme": "ferc_cid", "identifier": cid, **entity, **common,
                            "method": {"type": "issuer_exact", "evidence_ref": ref},
                        })

            assertion = {"entity_kind": "company", "entity_id": company_id(1), "scheme": "phmsa_opid", "identifier": "47"}
            history["evidence"].append(dict(opid_record, issuer_assertion=assertion))
            history["links"].append({
                "ref_id": "operator47", **assertion, "valid": opid_valid, "evidence_refs": [opid_record["ref_id"]],
                "method": {"type": "issuer_exact", "evidence_ref": opid_record["ref_id"]}, **admission(opid_raw),
            })
            ingest_w("admitted_crosswalk_history", history_id, history)
            bad_history = deepcopy(history)
            bad_history["evidence"][0]["binding"]["source_sha256s"] = [_sha("different filing")]
            ingest_w("admitted_crosswalk_history", "f6-wrong-source", bad_history)

            def mk_lin_payload(manifest: str, plan_pin: str | None = None) -> dict[str, Any]:
                d: dict[str, Any] = {
                    "scope": lin_scope,
                    "scope_tag": "w25-lin",
                    "manifest": manifest,
                    "base_period": {"start": p19_s, "end": p19_e},
                    "end_period": {"start": p24_s, "end": p24_e},
                    "barrel_mile_basis": bm_basis,
                    "basis_source": "src-basis",
                    "ppi": {"series": "WPUSOP3000", "base": "200", "end": "220", "authority": "src-ppi"},
                    "quantiles": "type7",
                    "quantile_source": "src-quantiles",
                    "rows": lin_plan_rows,
                    "sources": [
                        {"id": manifest, "pin": {"type": "artifact", "digest": lin_elig_dig}, "uri": "https://ferc.gov/rm26-6", "locator": "manifest", "available_to_decider": {"at": lin_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([lin_elig_dig], terms_dig)}},
                        {"id": "src-f6-filings", "pin": {"type": "raw", "digest": lin_fil_sha}, "uri": "https://ferc.gov/f6/w25", "locator": "p700", "available_to_decider": {"at": lin_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([lin_fil_sha], terms_dig)}},
                        {"id": "src-basis", "pin": {"type": "artifact", "digest": basis_bm_src}, "uri": "https://ferc.gov/basis", "locator": "bm-60f", "available_to_decider": {"at": lin_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([basis_bm_src], terms_dig)}},
                        {"id": "src-ppi", "pin": {"type": "artifact", "digest": lin_ppi_dig}, "uri": "https://bls.gov/ppi", "locator": "WPUSOP3000", "available_to_decider": {"at": lin_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([lin_ppi_dig], terms_dig)}},
                        {"id": "src-quantiles", "pin": {"type": "artifact", "digest": lin_q_dig}, "uri": "https://ferc.gov/rm26-6", "locator": "type7", "available_to_decider": {"at": lin_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([lin_q_dig], terms_dig)}},
                        {"id": "src-elig", "pin": {"type": "artifact", "digest": lin_elig_dig}, "uri": "https://ferc.gov/rm26-6", "locator": "roster", "available_to_decider": {"at": lin_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([lin_elig_dig], terms_dig)}},
                    ],
                    "selections": lin_selections,
                }
                if plan_pin is not None:
                    d["plan_pin"] = plan_pin
                return d

            ingest_w("admitted_lineage_plan", "lin-w25", mk_lin_payload("lin.rm26-6.w25"))
            ingest_w("admitted_lineage_plan", "lin-badpin", mk_lin_payload("lin.rm26-6.badpin", _h("wrong.plan.pin")))
            # Separately admitted inputs. The comparator and source facts remain unchanged.
            adjusted = deepcopy(mk_lin_payload("lin.rm26-6.adjusted"))
            adjustment = {"type": "final_roe_adjustment", "delta": "5", "authority": "src-adjustment"}
            adjusted["rows"][0]["disposition"]["operands"][0]["transforms"].append(adjustment)
            adjusted["sources"].append(dict(adjusted["sources"][-1], id="src-adjustment", locator="2019-roe"))
            ingest_w("admitted_lineage_plan", "lin-roe", adjusted)
            missing = deepcopy(adjusted)
            missing["manifest"] = "lin.rm26-6.missing"
            missing["selections"] = lin_selections[1:]
            ingest_w("admitted_lineage_plan", "lin-missing", missing)

            ex, lin_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "lineage_kahn", "--mapping-id", "lin-w25", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_lin_f)],
                "ratebase.screen",
                {"recipe": "lineage_kahn", "mapping_id": "lin-w25", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_lin},
                None,
            )
            ld = lin_env.get("data", {})
            lin_ok = (
                ex == 0
                and ld.get("engine") == "fpline-ratebase::lineage::Reconstruction::project"
                and ld.get("arithmetic_status") == "complete"
                and ld.get("lineage_status") == "incomplete"
                and "IdentityResolutionRequired" in (ld.get("issues") or [])
                and ld.get("differential_pp") == wp_diff_pp
            )
            emit_step("w25.lineage_kahn_project", ms, lin_ok, "accepted", why=None if lin_ok else f"unexpected lineage project: rc={ex} env={lin_env}", exec_rec=exec_r)

            ex, lcmp_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "lineage_kahn", "--mapping-id", "lin-w25", "--workpaper-id", "wp-w25", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_lin_f)],
                "ratebase.screen",
                {"recipe": "lineage_kahn", "mapping_id": "lin-w25", "workpaper_id": "wp-w25", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_lin},
                None,
            )
            lcd = lcmp_env.get("data", {})
            lcmp_ok = (
                ex == 0
                and lcd.get("engine") == "fpline-ratebase::lineage::Reconstruction::compare_workpaper"
                and lcd.get("arithmetic_verdict") == "exact_tie"
                and lcd.get("lineage_status") == "incomplete"
                and lcd.get("mismatch_count") == 0
            )
            emit_step("w25.lineage_kahn_compare_workpaper_exact_tie", ms, lcmp_ok, "accepted", why=None if lcmp_ok else f"unexpected lineage compare: rc={ex} env={lcmp_env}", exec_rec=exec_r)

            def review_lineage(plan: str, cid: str | None = None, pin: str | None = None,
                               oracle: str | None = None, use: dict[str, Any] | None = None,
                               policy: str = "pol-w25", at: int = cut_unix, history: str | None = None):
                disclosure = use_lin if use is None else use
                path = use_lin_f if use is None else wfile("lineage-denied", disclosure)
                anchor = lcmp_env["anchor"]
                argv = ["ratebase", "known-answer", "run", "KA-RB-01R", "--mapping-id", plan,
                        "--workpaper-id", "wp-w25", "--policy-id", policy,
                        "--cut-unix-secs", str(at), "--disclosure-use-file", str(path),
                        "--as-of", anchor, "--allow-older-cut"]
                params = dict(ka_id="KA-RB-01R", mapping_id=plan, workpaper_id="wp-w25",
                              policy_id=policy, cut_unix_secs=str(at), disclosure_use=disclosure,
                              as_of=anchor, allow_older_cut=True)
                for key, value in (("company_id", cid), ("comparison_digest", pin), ("oracle", oracle), ("history_id", history)):
                    if value is not None:
                        argv.extend(["--" + key.replace("_", "-"), value])
                        params[key] = value
                return cli.invoke(cred_path, argv, "ratebase.known_answer", params, None)

            ex, summary, _, exec_r, ms = review_lineage("lin-w25")
            review = summary.get("data", {})
            compared = lcd["comparison_digest"]
            cohort = review.get("cohort") or {}
            emit_step("w25.lineage_review_full_cohort", ms, (
                ex == 0 and review.get("ka_id") == "KA-RB-01R"
                and review.get("comparison_digest") == compared and review.get("plan_digest") == lcd["plan_digest"]
                and review.get("status") == "incomplete" and review.get("known_answer_qualified") is False
                and review.get("arithmetic_verdict") == "exact_tie" and review.get("row_count") == 4
                and review.get("returned_rows") == 4 and "filer" not in review
                and cohort.get("eligible_count") == 3 and cohort.get("retained_cids") == ["C000101", "C000103"]
                and review["differential"]["residual_pp"] == 0
            ), "accepted", exec_rec=exec_r)

            ex, pairing, _, exec_r, ms = cli.invoke(
                cred_path,
                ["alignment", "xwalk", "get", "ferc_cid:C000101", "--compare-to", "phmsa_opid:47",
                 "--history-id", history_id, "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix),
                 "--as-of", lcmp_env["anchor"],
                 "--valid-at-unix-secs", str(p24_e - 1), "--disclosure-use-file", str(use_pair_f)],
                "alignment.xwalk.get",
                {"scheme": "ferc_cid", "identifier": "C000101", "compare_to": "phmsa_opid:47", "history_id": history_id,
                 "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "as_of": lcmp_env["anchor"], "valid_at_unix_secs": p24_e - 1,
                 "disclosure_use": use_pair}, None,
            )
            pair = pairing.get("data") or {}
            expected_company = {"kind": "company", "company": company_id(1), "confidence": "1.000000", "bound": True}
            expected_pair = tl.capture_typed_value({
                "rc": 0, "event": "result", "history": history_id, "same": True, "decision": cut_unix,
                "valid": p24_e - 1, "anchor_bound": True, "digest_bound": True, "independent_links": True,
                "left": dict(expected_company, scheme="ferc_cid", identifier="C000101"),
                "right": dict(expected_company, scheme="phmsa_opid", identifier="47"),
            })
            actual_pair = tl.capture_typed_value(_company_answer(ex, pairing, lcmp_env["anchor"]))
            pair_ok = actual_pair == expected_pair
            writer.emit(
                step="w25.q_data_06_golden",
                inputs={"history": tl.blake3_bytes(tl.canonical_json(history).encode()),
                        "filing": f"sha256:{lin_fil_sha}", "opid": f"sha256:{opid_raw}"},
                expected=dict(expected_pair, src="spec:BD-072/Q-DATA-06"), observed=actual_pair, cmp_op="eq",
                verdict="PASS" if pair_ok else "FAIL", decision="accepted",
                reason=None if pair_ok else "CID and OPID failed the synthetic issuer comparison",
                refusal=None, fault=None, exec_rec=exec_r, elapsed_ms=ms,
            )

            # Follow the winning OPID link using a grant that excludes source text.
            opid_link = ((pair.get("right", {}).get("decision_join") or {}).get("link_ids") or ["00" * 32])[0]
            ex, explained, _, exec_r, ms = cli.invoke(
                cred_path,
                ["alignment", "xwalk", "explain", opid_link, "--history-id", history_id,
                 "--policy-id", "pol-w25-numeric", "--cut-unix-secs", str(cut_unix), "--as-of", lcmp_env["anchor"],
                 "--valid-at-unix-secs", str(p24_e - 1), "--disclosure-use-file", str(use_pair_f)],
                "alignment.xwalk.explain",
                {"link_id": opid_link, "history_id": history_id, "policy_id": "pol-w25-numeric",
                 "cut_unix_secs": cut_unix, "as_of": lcmp_env["anchor"], "valid_at_unix_secs": p24_e - 1,
                 "disclosure_use": use_pair}, None,
            )
            trace = explained.get("data") or {}
            opid_row = next((e for e in trace.get("evidence", []) if e["source_sha256"] == opid_raw), {})
            snapshot = opid_row.get("snapshot") or {}
            pins = snapshot.get("manifest") or {}
            emit_step("w25.opid_manifest_without_source_text", ms, (
                ex == 0 and trace.get("untrusted") == [] and "https://example.org" not in str(trace)
                and opid_record["url"] not in str(trace)
                and opid_row["url_ref"] is None and opid_row["locator"]["row_ref"] is None
                and snapshot["grain"] == "phmsa_opid" and snapshot["schema_sha256"] == opid_schema
                and snapshot["content_digest"] == opid_table and len(pins["digest"]) == 64
                and pins["source"] == opid_manifest and pins["review_source"] == opid_review
                and pins["opid_sha256"] == opid_raw and pins["county_mileage_sha256"] == expected["county"]
                and pins["eia176_company_sha256"] == expected["eia"] and pins["vintage"] == "2024"
                and any(e["locator"].get("fact_id") == lin_plan_rows[0]["disposition"]["operands"][1]["initial"]["fact_id"]
                        for e in trace["evidence"])
            ), "accepted", exec_rec=exec_r)

            numeric_refused = _audit_draw(files_dir / "identity", opid_record, trace, opid_link,
                                          cut_unix, numeric=True)
            ex, full, _, exec_r, ms = cli.invoke(
                cred_path,
                ["alignment", "xwalk", "explain", opid_link, "--history-id", history_id,
                 "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--as-of", lcmp_env["anchor"],
                 "--valid-at-unix-secs", str(p24_e - 1), "--disclosure-use-file", str(use_pair_f)],
                "alignment.xwalk.explain",
                {"link_id": opid_link, "history_id": history_id, "policy_id": "pol-w25",
                 "cut_unix_secs": cut_unix, "as_of": lcmp_env["anchor"], "valid_at_unix_secs": p24_e - 1,
                 "disclosure_use": use_pair}, None,
            )
            review_trace = full.get("data") or {}
            admitted = (ex == 0 and review_trace.get("cut") == trace["cut"]
                        and review_trace["cut"]["anchor"] == lcmp_env["anchor"]
                        and _audit_draw(files_dir / "identity", opid_record, review_trace, opid_link,
                                        cut_unix, numeric=False))
            observed = tl.capture_typed_value({"review_draw": admitted, "numeric_only_refused": numeric_refused})
            wanted = tl.capture_typed_value({"review_draw": True, "numeric_only_refused": True})
            writer.emit(
                step="w25.xwalk_audit_intake", inputs={"manifest": "sha256:" + opid_manifest,
                                                       "review": "sha256:" + opid_review},
                expected=dict(wanted, src="spec:BD-073"), observed=observed, cmp_op="eq",
                verdict="PASS" if observed == wanted else "FAIL", decision="accepted",
                reason=None if observed == wanted else "Coupon issuer review disclosure mismatch",
                refusal=None, fault=None, exec_rec=exec_r, elapsed_ms=ms,
            )

            def ask_identity(cid: str, opid: str = "47", policy: str = "pol-w25", *,
                             at: int = cut_unix, use: dict[str, Any] | None = None):
                anchor = lcmp_env["anchor"]
                path = use_pair_f if use is None else wfile("crosswalk-limited", use)
                return cli.invoke(
                    cred_path, ["question", "run", "Q-DATA-06", "--company-id", cid, "--opid", opid,
                                "--history-id", history_id, "--policy-id", policy,
                                "--cut-unix-secs", str(at), "--valid-at-unix-secs", str(p24_e - 1),
                                "--as-of", anchor, "--disclosure-use-file", str(path)],
                    "question.run", dict(question_id="Q-DATA-06", company_id=cid, opid=opid,
                                         history_id=history_id, policy_id=policy, cut_unix_secs=at,
                                         valid_at_unix_secs=p24_e - 1, as_of=anchor,
                                         disclosure_use=use_pair if use is None else use), None)

            for numeric, policy, original in [(True, "pol-w25-numeric", trace), (False, "pol-w25", review_trace)]:
                rc, answer, _, rec, elapsed = ask_identity("C000101", policy=policy)
                ok = (rc == 0 and pair_ok and _identity_question_matches(answer, pairing, original, numeric=numeric)
                      and (not numeric or opid_record["url"] not in str(answer)))
                emit_step(f"w25.question_identity_{'numeric' if numeric else 'review'}", elapsed, ok,
                          "accepted", exec_rec=rec, spec="BD-048")

            rc, other, _, rec, elapsed = ask_identity("C000102")
            other_data = other.get("data") or {}
            emit_step("w25.question_identity_different", elapsed, (
                rc == 0 and other_data.get("same_company") is False
                and (other_data.get("cid_join") or {}).get("entity_id") == company_id(4)
                and (other_data.get("opid_join") or {}).get("entity_id") == company_id(1)
                and other_data.get("authority_unchanged") is True and other_data.get("steps_executed") == 3
            ), "accepted", exec_rec=rec, spec="BD-048")

            rc, conflict, _, rec, elapsed = ask_identity("C000103")
            conflict_data = conflict.get("data") or {}
            attempted = conflict_data.get("steps") or []
            emit_step("w25.question_identity_conflict", elapsed, (
                rc == 0 and conflict_data.get("answered_by_expected_refusal") is True
                and "same_company" not in conflict_data and conflict_data.get("authority_unchanged") is True
                and len(attempted) == 1 and attempted[0].get("expected_refusal_answer") is True
                and km._refusal_pair(attempted[0]["envelope"])[0] == "FPLINE-REF-248"
            ), "accepted", exec_rec=rec, spec="BD-048")

            # Withhold the operator sources while retaining the FERC grant.
            # Hidden and absent matches must be indistinguishable to the reader.
            limited = dict(use_pair, sources=[s for s in use_pair["sources"] if s["source"] == lin_fil_sha])
            assert len(limited["sources"]) == 1 < len(use_pair["sources"])
            for case, kwargs, code in [
                ("absent", dict(opid="48"), 201),
                ("restricted", dict(use=limited), 201),
                ("future", dict(at=4_000_000_000), 208),
            ]:
                rc, refused, _, rec, elapsed = ask_identity("C000101", **kwargs)
                missing = refused.get("data") or {}
                emit_step(f"w25.question_identity_{case}", elapsed, (
                    rc != 0 and km._refusal_pair(refused)[0] == f"FPLINE-REF-{code}"
                    and missing.get("answered_by_expected_refusal") is False
                    and missing.get("steps_executed") == 1 and missing.get("authority_unchanged") is True
                    and not any(k in missing for k in ("same_company", "cid_join", "opid_join", "comparison_digest"))
                    and not any(pin in str(refused) for pin in (company_id(1), opid_link, opid_raw, opid_record["url"]))
                ), "refused", refusal=_refusal_obj(refused), exec_rec=rec, spec="BD-048")

            ex, linked, _, exec_r, ms = review_lineage("lin-w25", pin=compared, history=history_id)
            linked_data = linked.get("data") or {}
            identity = linked_data.get("identity") or {}
            filers = {row["cid"]: row for row in identity.get("rows", [])}
            emit_step("w25.form6_respondent_continuity", ms, (
                ex == 0 and linked_data.get("comparison_digest") == compared
                and linked_data["known_answer_qualified"] is False and linked_data["status"] == "incomplete"
                and identity["cid_count"] == 3 and len(identity["identity_digest"]) == 64
                and identity["same_company_count"] == identity["changed_company_count"] == identity["incomplete_count"] == 1
                and {cid: row["status"] for cid, row in filers.items()} == {
                    "C000101": "same_company", "C000102": "company_changed", "C000103": "incomplete",
                }
                and filers["C000101"]["base"]["valid_at_unix_secs"] == p19_e - 1
                and filers["C000101"]["end"]["valid_at_unix_secs"] == p24_e - 1
                and pair_ok and filers["C000101"]["end"]["decision_join"] == pair["left"]["decision_join"]
                and filers["C000102"]["base"]["decision_join"]["entity_id"] == company_id(2)
                and filers["C000102"]["end"]["decision_join"]["entity_id"] == company_id(4)
                and filers["C000103"]["end"]["decision_join"] is None
                and filers["C000103"]["end"]["refusal_code"] == 248
                and len(filers["C000103"]["end"]["link_ids"]) == 2
            ), "accepted", exec_rec=exec_r)
            ex, one, _, exec_r, ms = review_lineage("lin-w25", "C000101", compared, history=history_id)
            emit_step("w25.form6_filtered_full_digest", ms, (
                ex == 0 and one["data"]["identity"] == dict(identity, rows=[filers["C000101"]])
            ), "accepted", exec_rec=exec_r)

            ex, detail, _, exec_r, ms = review_lineage("lin-w25", "C000101", compared)
            detail_data = detail["data"]
            filing = detail_data["filer"]
            base = filing["operands"]["base_cost"]
            raw_fact = base["facts"][0]
            cost = detail_data["rows"][0]["operands"]["base_cost"]
            quoted = {q["source_ref"]: q["text"] for q in detail_data["untrusted"]}
            emit_step("w25.lineage_review_cid_original_fact", ms, (
                ex == 0 and detail_data.get("comparison_pin_checked") is True
                and detail_data["row_count"] == 4 and detail_data["returned_rows"] == 1
                and detail_data["cohort"] == cohort and detail_data["comparison_digest"] == compared
                and filing["cid"] == "C000101" and filing["disposition"] == "eligible"
                and any(i["issue"] == "IdentityResolutionRequired" for i in filing["issues"])
                and base["amount"] == "1000000" and base["unit"] == "USD" and base["steps"] == []
                and raw_fact["fact_id"] == lin_plan_rows[0]["disposition"]["operands"][0]["initial"]["fact_id"]
                and raw_fact["source_sha256"] == lin_fil_sha and raw_fact["filing_id"] == "fil-f6-C000101-2019"
                and lin_fil_sha in raw_fact["material_source_sha256s"]
                and raw_fact["key"]["locator"] == dict(kind="page_line", page="700", line="9", column="current-year")
                and raw_fact["key"]["vintage"]["kind"] == "originally_filed"
                and quoted.get(raw_fact["authority"]["locator_ref"]) == "p700"
                and cost["cell"] == dict(sheet="Data", cell="B2") and cost["residual"] == "0"
                and detail_data["rows"][0]["operands"]["base_barrel_miles"]["observed"] == "100000"
            ), "accepted", exec_rec=exec_r)

            ex, numeric, _, exec_r, ms = review_lineage("lin-w25", "C000101", policy="pol-w25-numeric")
            numeric_data = numeric["data"]
            source = numeric_data["filer"]["operands"]["base_cost"]["facts"][0]["authority"]
            emit_step("w25.lineage_review_typed_only", ms, (
                ex == 0 and numeric_data["cohort"] == cohort and numeric_data["untrusted"] == []
                and source["uri_ref"] is None and source["locator_ref"] is None and source["source"] == lin_fil_sha
                and "https://ferc.gov/f6/w25" not in json.dumps(numeric_data)
            ), "accepted", exec_rec=exec_r)

            ex, exclusion, _, exec_r, ms = review_lineage("lin-w25", "C000199", compared)
            omitted = exclusion["data"]["filer"]
            emit_step("w25.lineage_review_exclusion", ms, (
                ex == 0 and omitted["disposition"] == "excluded" and omitted["operands"] == {}
                and omitted["exclusion_reason"] == "missing-2019" and exclusion["data"]["cohort"] == cohort
            ), "accepted", exec_rec=exec_r)

            ex, revised, _, exec_r, ms = review_lineage("lin-roe", "C000101")
            revised_data = revised["data"]
            step = revised_data["filer"]["operands"]["base_cost"]["steps"][0]
            emit_step("w25.lineage_review_roe_residual", ms, (
                ex == 0 and revised_data["arithmetic_verdict"] == "failed" and revised_data["status"] == "failed"
                and revised_data["known_answer_qualified"] is False and revised_data["comparison_digest"] != compared
                and step["kind"] == "final_roe_adjustment" and step["before"] == "1000000"
                and step["after"] == "1000005" and step["parameter"] == "5"
                and revised_data["rows"][0]["operands"]["base_cost"]["residual"] == "5"
                and any(m.get("operand") == "base_cost" and m.get("residual") == "5"
                        for m in revised_data["mismatches"])
            ), "accepted", exec_rec=exec_r)

            ex, gap, _, exec_r, ms = review_lineage("lin-missing", "C000101")
            gap_data = gap["data"]
            absent = gap_data["filer"]["operands"]["base_cost"]
            emit_step("w25.lineage_review_missing_fact", ms, (
                ex == 0 and gap_data["status"] == "incomplete" and gap_data["cohort"] is None
                and gap_data["differential"] is None and absent["amount"] is None and absent["facts"] == []
                and absent["required_facts"][0]["fact_id"] == raw_fact["fact_id"]
                and gap_data["rows"][0]["operands"]["base_cost"]["residual"] is None
                and absent["steps"] == [] and absent["planned_steps"] == [{
                    "kind": "final_roe_adjustment", "source": "src-adjustment",
                    "parameter": "5", "added_fact": None,
                }]
                and {"issue": "MissingFact", "fact_id": raw_fact["fact_id"], "refusal_code": 270} in absent["issues"]
            ), "accepted", exec_rec=exec_r)

            for case, kwargs, code in [
                ("wrong_pin", dict(pin=_h("different comparison")), 270),
                ("wrong_identity_source", dict(history="f6-wrong-source"), 246),
                ("wrong_accession", dict(oracle="final"), 270),
                ("unknown_cid", dict(cid="C000999"), 270),
                ("wrong_form", dict(use=dict(use_lin, form="free_text")), 201),
                ("wrong_venue", dict(use=dict(use_lin, venue=use_wp["venue"])), 201),
                ("future_decision", dict(at=4_000_000_000), 208),
            ]:
                ex, refused, _, exec_r, ms = review_lineage("lin-w25", **kwargs)
                emit_step("w25.lineage_review_" + case, ms, (
                    ex != 0 and refused.get("event") == "refusal"
                    and refused["refusal"]["code"] == f"FPLINE-REF-{code}"
                    and not {"filer", "cohort", "rows", "comparison_digest", "identity"} & refused.get("data", {}).keys()
                ), "refused", exec_rec=exec_r, refusal=_refusal_obj(refused))

            ex, lbp_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "lineage_kahn", "--mapping-id", "lin-badpin", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_lin_f)],
                "ratebase.screen",
                {"recipe": "lineage_kahn", "mapping_id": "lin-badpin", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_lin},
                None,
            )
            lbp_ok = ex != 0 and lbp_env.get("event") == "refusal"
            emit_step("w25.lineage_kahn_bad_pin_refused", ms, lbp_ok, "refused", why=None if lbp_ok else f"expected plan pin refusal: rc={ex} env={lbp_env}", exec_rec=exec_r, refusal=_refusal_obj(lbp_env))

            # ==================================================================
            # 3. BD-080: Keystone filing reconcile_year + reconcile_panel (6 yrs)
            # ==================================================================
            bbl_basis = _bbl_basis(basis_bbl_src)
            ks_pub = _unix(2026, 4, 20)
            ks_avail = _unix(2026, 4, 21)
            ks_ext = {"parser": "ferc-f6", "parser_version": "v1"}
            ks_pol = {"type": "latest_as_known_at", "at": cut_unix}
            ks_scope = {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol}
            ks_years_payload: list[dict[str, Any]] = []
            # 100 thousand_m3/day Heavy + 0 Light -> ~229,955,000 bbl/yr (using exact 6.289810770432105 bbl/m3)
            for yr in range(2020, 2026):
                ys, ye = _unix(yr, 1, 1), _unix(yr + 1, 1, 1)
                act_s = f"act-ks-{yr}"
                fid = f"fil-ks-f6-{yr}"
                ingest_f_act(act_s, "C001060", fid, ys, ye, ks_pub, ks_fil_sha)
                days_in_yr = 366 if calendar.isleap(yr) else 365
                # 100 thousand m3/day * days_in_yr * 1000 m3 * 6.289810770432105 bbl/m3
                exact_bbl = round(100_000 * days_in_yr * 6.289810770432105)
                if yr == 2020:
                    locator = {"type": "page_line", "page": "700", "line": "11", "column": "current"}
                    coord = {"type": "legacy_dbf", "table": "f6_annual_cost_serv", "respondent": 286, "row": 110, "column": "current"}
                else:
                    locator = {
                        "type": "xbrl",
                        "element": {"namespace": "https://ferc.gov/form6/2025", "local_name": "NumberOfBarrelsReceivedAndDeliveredOutInterstate"},
                        "context": f"ctx-{yr}",
                        "dimensions": [],
                    }
                    coord = {"type": "xbrl", "taxonomy_namespace": "https://ferc.gov/form6/2025"}
                cell = {"respondent": {"cid": "C001060"}, "form": "6", "period": {"start": ys, "end": ye}, "locator": locator}
                ff_env = ingest_w("admitted_filing_fact", f"ff-ks-{yr}", {
                    "scope_tag": "w25-ks",
                    "world": WORLD,
                    "key": {"cell": cell, "vintage": "originally_filed"},
                    "filing_id": fid,
                    "filing_act_ref": act_s,
                    "value": {
                        "type": "quantity",
                        "kind": "liq_volume",
                        "mantissa": str(exact_bbl),
                        "scale": 0,
                        "source_scale": 0,
                        "reporting_scale": 0,
                        "basis": bbl_basis,
                    },
                    "publication_time": {"at": ks_pub},
                    "raw_token": str(exact_bbl),
                    "source_sha256": ks_fil_sha,
                    "extraction": ks_ext,
                    "confidentiality": [],
                    "rights": _rights_list([ks_fil_sha], terms_dig),
                    "source_restrictions": {"label": [], "rights": _rights_list([ks_fil_sha], terms_dig)},
                    "available_to_decider": {"at": ks_avail},
                    "admission_restrictions": {"label": [], "rights": _rights_list([ks_fil_sha], terms_dig)},
                })
                obs = []
                rec_base = (yr - 2020) * 24
                for mo in range(1, 13):
                    obs.append({
                        "record": rec_base + (mo - 1) * 2 + 1, "year": yr, "month": mo, "product": "heavy",
                        "company": "TransCanada Keystone Pipeline, LP", "point": "International boundary at or near Haskett, Manitoba", "trade_type": "Export",
                        "direction": "into_us", "unit": "thousand_m3_per_day", "daily_token": "60",
                    })
                    obs.append({
                        "record": rec_base + (mo - 1) * 2 + 2, "year": yr, "month": mo, "product": "light",
                        "company": "TransCanada Keystone Pipeline, LP", "point": "International boundary at or near Haskett, Manitoba", "trade_type": "Export",
                        "direction": "into_us", "unit": "thousand_m3_per_day", "daily_token": "40",
                    })
                ks_years_payload.append({
                    "binding": {
                        "raw_mapping_sha256": ks_map_sha,
                        "year": yr,
                        "reporting_utc_offset_seconds": 0,
                        "published_company": "TransCanada Keystone Pipeline, LP",
                        "selected_fact": ff_env["data"]["canonical_id"],
                        "filed_source_sha256": ks_fil_sha,
                        "coordinate": coord,
                        "filed_basis": bbl_basis,
                        "available_to_decider": {"at": ks_avail},
                        "admission_restrictions": {"label": [], "rights": _rights_list([ks_map_sha], terms_dig)},
                    },
                    "snapshot": _source_pin(f"rcpt_ks_{yr}", ks_cer_sha, f"cer/keystone/{yr}", "2026-04-01", ks_pub, ks_avail, terms_dig),
                    "cer_admission": {"available_to_decider": {"at": ks_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([ks_cer_sha], terms_dig)}},
                    "observations": obs,
                    "filing_binding": {"cell": cell, "extraction": ks_ext, "source_sha256s": [ks_fil_sha]},
                })

            ingest_w("admitted_keystone_panel", "ks-panel-6", {
                "scope": ks_scope, "scope_tag": "w25-ks", "vintage_policy": ks_pol, "years": ks_years_payload,
            })
            ingest_w("admitted_keystone_panel", "ks-panel-1", {
                "scope": ks_scope, "scope_tag": "w25-ks", "vintage_policy": ks_pol, "years": ks_years_payload[:1],
            })

            ex, ksy_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "keystone", "--mapping-id", "ks-panel-6", "--year", "2020", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_ks_f)],
                "ratebase.screen",
                {"recipe": "keystone", "mapping_id": "ks-panel-6", "year": 2020, "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_ks},
                None,
            )
            ksyd = ksy_env.get("data", {})
            ksy_ok = ex == 0 and ksyd.get("engine") == "fpline-regscreen::keystone::reconcile_year" and ksyd.get("within_one_percent") is True and str(ksyd.get("year")) == "2020"
            emit_step("w25.keystone_filing_reconcile_year_2020_dbf", ms, ksy_ok, "accepted", why=None if ksy_ok else f"unexpected keystone year: rc={ex} env={ksy_env}", exec_rec=exec_r)

            ex, ksp_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "keystone", "--mapping-id", "ks-panel-6", "--panel", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_ks_f)],
                "ratebase.screen",
                {"recipe": "keystone", "mapping_id": "ks-panel-6", "panel": True, "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_ks},
                None,
            )
            kspd = ksp_env.get("data", {})
            ksp_ok = ex == 0 and kspd.get("engine") == "fpline-regscreen::keystone::reconcile_panel" and kspd.get("year_count") == 6 and kspd.get("all_within_one_percent") is True
            emit_step("w25.keystone_filing_reconcile_panel_6yr", ms, ksp_ok, "accepted", why=None if ksp_ok else f"unexpected keystone panel: rc={ex} env={ksp_env}", exec_rec=exec_r)

            ex, ksi_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "keystone", "--mapping-id", "ks-panel-1", "--panel", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_ks_f)],
                "ratebase.screen",
                {"recipe": "keystone", "mapping_id": "ks-panel-1", "panel": True, "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_ks},
                None,
            )
            ksi_ok = ex != 0 and ksi_env.get("event") == "refusal" and (ksi_env.get("refusal") or {}).get("code") == "FPLINE-REF-270"
            emit_step("w25.keystone_panel_incomplete_refused_270", ms, ksi_ok, "refused", why=None if ksi_ok else f"expected 270 incomplete: rc={ex} env={ksi_env}", exec_rec=exec_r, refusal=_refusal_obj(ksi_env))

            # ==================================================================
            # 4. BD-411/BD-084: cross_schedule_fuel Comparison C CER
            # ==================================================================
            dth_basis = _dth_basis(basis_dth_src)
            cer_pub = _unix(2025, 4, 15)
            cer_avail = _unix(2025, 5, 1)
            cer_ext = {"parser": "xbrl", "parser_version": "v1"}
            fy24_s, fy24_e = _unix(2024, 1, 1), _unix(2025, 1, 1)
            q24 = [(_unix(2024, 1, 1), _unix(2024, 4, 1)), (_unix(2024, 4, 1), _unix(2024, 7, 1)), (_unix(2024, 7, 1), _unix(2024, 10, 1)), (_unix(2024, 10, 1), _unix(2025, 1, 1))]
            ingest_f_act("act-cer-f2-24", "C000640", "fil-cer-f2-24", fy24_s, fy24_e, cer_pub, cer_ann_sha, "nga4")
            ingest_f_act("act-cer-3q-24", "C000640", "fil-cer-3q-24", fy24_s, fy24_e, cer_pub, cer_q_sha, "nga4")

            def ingest_cer_dth(subj: str, form: str, fid: str, act_r: str, ps: int, pe: int, line_no: str, val_dth: int, src: str) -> dict[str, Any]:
                cell = {"respondent": {"cid": "C000640"}, "form": form, "period": {"start": ps, "end": pe}, "locator": {"type": "page_line", "page": "520", "line": line_no, "column": "b"}}
                ingest_w("admitted_filing_fact", subj, {
                    "scope_tag": "w25-cer", "world": WORLD, "key": {"cell": cell, "vintage": "originally_filed"},
                    "filing_id": fid, "filing_act_ref": act_r,
                    "value": {"type": "quantity", "kind": "energy", "mantissa": str(val_dth), "scale": 0, "source_scale": 0, "reporting_scale": 0, "basis": dth_basis},
                    "publication_time": {"at": cer_pub}, "raw_token": str(val_dth), "source_sha256": src, "extraction": cer_ext,
                    "confidentiality": [], "rights": _rights_list([src], terms_dig),
                    "source_restrictions": {"label": [], "rights": _rights_list([src], terms_dig)},
                    "available_to_decider": {"at": cer_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([src], terms_dig)},
                })
                return {"cell": cell, "extraction": cer_ext, "source_sha256s": [src]}

            # 2024 is leap year (366 days): Q1=91, Q2=91, Q3=92, Q4=92 days.
            # At 1000 GJ/day (~947.82 Dth/day), daily CER is below 1100 Dth/day receipts -> Coverage!
            b_rcpt_ann = ingest_cer_dth("ff-cer-rcpt-ann", "2", "fil-cer-f2-24", "act-cer-f2-24", fy24_s, fy24_e, "16", 402_600, cer_ann_sha)
            q_days = [91, 91, 92, 92]
            q_reqs_cer = []
            for qi, ((qs, qe), nd) in enumerate(zip(q24, q_days), start=1):
                if qi < 4:
                    bq = ingest_cer_dth(f"ff-cer-rcpt-q{qi}", "3Q", "fil-cer-3q-24", "act-cer-3q-24", qs, qe, "16", nd * 1100, cer_q_sha)
                    q_src = cer_q_sha
                else:
                    bq = ingest_cer_dth("ff-cer-rcpt-q4", "2", "fil-cer-f2-24", "act-cer-f2-24", qs, qe, "16", nd * 1100, cer_ann_sha)
                    q_src = cer_ann_sha
                q_reqs_cer.append({
                    "mapping_source": cer_map_sha,
                    "respondent": {"cid": "C000640"},
                    "coordinate": {"type": "page_line", "page": "520", "line": "16", "column": "b"},
                    "quarter": qi,
                    "inputs": {"type": "direct", "source": bq},
                    "available_to_decider": {"at": cer_avail},
                    "admission_restrictions": {"label": [], "rights": _rights_list([cer_map_sha, q_src], terms_dig)},
                })

            cer_days = []
            cur_d = date(2024, 1, 1)
            while cur_d <= date(2024, 12, 31):
                cer_days.append({"date": cur_d.isoformat(), "energy_gj": "1000", "source": cer_series_sha, "locator": f"row/{cur_d.isoformat()}"})
                cur_d += timedelta(days=1)

            ser_key = {"company": "Alliance Pipeline Ltd.", "pipeline": "Alliance", "point": "Elmore", "direction": "Export", "trade_type": "Export", "commodity": "natural_gas", "product": None}
            ingest_w("admitted_cross_schedule_fuel", "csf-cer-w25", {
                "id": "csf.cer.w25",
                "mapping_source": cer_map_sha,
                "tolerance_source": cer_tol_sha,
                "scope": {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol},
                "scope_tag": "w25-cer",
                "vintage_policy": {"type": "latest_as_known_at", "at": cut_unix},
                "reporting_utc_offset_seconds": 0,
                "energy_basis": dth_basis,
                "cases": [{
                    "cid": "C000640",
                    "year": 2024,
                    "system": "alliance-mainline",
                    "family": "gas_form2",
                    "vintage": "originally_filed",
                    "annual_filing_id": "fil-cer-f2-24",
                    "annual_source": cer_ann_sha,
                    "annual_quarters": [{
                        "id": "aq-rcpt-24",
                        "line": "receipts",
                        "annual": b_rcpt_ann,
                        "quarters": q_reqs_cer,
                    }],
                    "cer_comparison": {
                        "system": "alliance-mainline",
                        "cid": "C000640",
                        "commodity": "natural_gas",
                        "family": "gas_form2",
                        "last_complete_year": 2024,
                        "reporting_utc_offset_seconds": 0,
                        "energy_basis": dth_basis,
                        "mapping_source": cer_map_sha,
                        "available_to_decider": {"at": cer_avail},
                        "admission_restrictions": {"label": [], "rights": _rights_list([cer_map_sha, cer_ann_sha], terms_dig)},
                        "series_key": ser_key,
                        "series": {
                            "kind": "reported_gas_energy",
                            "publication": {"at": cer_pub},
                            "retrieved_at_unix": cer_avail,
                            "available_to_decider": {"at": cer_avail},
                            "admission_restrictions": {"label": [], "rights": _rights_list([cer_series_sha, cer_heat_sha], terms_dig)},
                            "selection_digest": _h("w25.cer.series.sel"),
                            "material_availability": {"at": cer_avail},
                            "sources": [cer_series_sha],
                            "reporting_utc_offset_seconds": 0,
                            "heat_basis": {"type": "fixed", "gigajoules_per_thousand_cubic_metres": "38800/1000", "source": cer_heat_sha},
                            "days": cer_days,
                        },
                        "annual_receipts": [{"year": 2024, "binding": b_rcpt_ann}],
                        "quarterly_receipts": [{"year": 2024, "request": qr} for qr in q_reqs_cer],
                        "meter_independence": "independent",
                        "explanations": [],
                    },
                }],
                "available_to_decider": {"at": cer_avail},
                "admission_restrictions": {"label": [], "rights": _rights_list(cer_sources, terms_dig)},
            })

            ex, cer_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "cross_schedule_fuel", "--mapping-id", "csf-cer-w25", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_cer_f)],
                "ratebase.screen",
                {"recipe": "cross_schedule_fuel", "mapping_id": "csf-cer-w25", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_cer},
                None,
            )
            cerd = cer_env.get("data", {})
            c0 = (cerd.get("cases") or [{}])[0].get("cer_comparison") or {}
            cer_ok = (
                ex == 0
                and cerd.get("engine") == "fpline-regscreen::cross_schedule_fuel::CrossScheduleSnapshot::project_for_with_cer"
                and c0.get("status") == "compared"
                and c0.get("window_count") == 5
                and all(w.get("class") == "coverage" for w in (c0.get("windows") or []))
            )
            emit_step("w25.cross_schedule_fuel_cer_comparison_c", ms, cer_ok, "accepted", why=None if cer_ok else f"unexpected CER comparison C: rc={ex} env={cer_env}", exec_rec=exec_r)

            # ==================================================================
            # 5. BD-079: fpline-tariff::pct::screen_pct
            # ==================================================================
            ps_m, pe_m = _unix(2024, 7, 1), _unix(2025, 7, 1)
            cs_m, ce_m = _unix(2025, 7, 1), _unix(2026, 7, 1)
            m_adm = cs_m - DAY

            def mk_mov(s_u: int, e_u: int) -> dict[str, Any]:
                return {"carrier": "C001060", "origin": "orig", "destination": "dest", "tariff_item": "ItemPCT", "customer_scope": {"specific": "committed"}, "effective": {"start": s_u, "end": e_u}}

            def ingest_lf_pct(subj: str, kind: str, issuer: Any, payload: dict[str, Any], s_u: int, e_u: int) -> tuple[str, str]:
                at = s_u - 10 * DAY
                env = ingest_w("admitted_legal_fact", subj, {
                    "kind": kind, "issuer": issuer, "instrument": {"identity": subj, "version": "v1", "locator": f"syn/{subj}/clause"},
                    "act": {"actor": "iss", "role": "owner", "world": WORLD, "at": at, "receipt": _h(subj), "origin": "ingested"},
                    "payload": payload, "time": {"act_time": {"at": at}, "effective": {"start": s_u, "end": e_u}, "publication_time": {"at": at + 1}, "record_time": {"source": "filing", "observed_at": at + 1, "offset_bound": 0}},
                    "status": "final", "jurisdiction": "ica", "provenance": {"sources": [pct_src_sha]},
                    "input_restrictions": [{"kind": "source", "id": pct_src_sha, "label": [], "rights": _rights_list([pct_src_sha], terms_dig)}],
                    "available_to_decider": {"at": at + 1},
                })
                return env["data"]["canonical_id"], env["data"]["cas_root"]

            rate_pay = lambda u: {"type": "rate", "schedule": "sched", "component": "comp", "value": {"ccy": "USD", "mantissa": str(u), "scale": 4, "kind": "liq_volume", "basis_id": "BASE-BBL-60F-GSV"}}
            pb_id, pb_w = ingest_lf_pct("pct-prev-basis", "order", "ferc", {"type": "clause", "locator": "syn/prev", "text_sha256": pct_src_sha}, ps_m, pe_m)
            cb_id, cb_w = ingest_lf_pct("pct-curr-basis", "order", "ferc", {"type": "clause", "locator": "syn/curr", "text_sha256": pct_src_sha}, cs_m, ce_m)
            ingest_lf_pct("pct-prior-ceil", "index_ceiling", {"type": "transporter", "id": "C001060"}, rate_pay(10000), ps_m, pe_m)
            ingest_lf_pct("pct-prior-rate", "rate_component", {"type": "transporter", "id": "C001060"}, rate_pay(8000), ps_m, pe_m)
            # 12.5% proposed rate increase (8000 -> 9000) within 1.15 ceiling (11500), vs 1% cost increase -> gap = +11.5 pp > 10 pp -> above_threshold!
            ingest_lf_pct("pct-prop-rate", "rate_component", {"type": "transporter", "id": "C001060"}, rate_pay(9000), cs_m, ce_m)
            ingest_lf_pct("pct-idx-notice", "notice", "ferc", {"type": "clause", "locator": "syn/notice", "text_sha256": pct_src_sha}, cs_m, ce_m)

            def mk_basis_pct(subj: str, lf_id: str, wit: str, s_u: int, e_u: int) -> dict[str, Any]:
                return {
                    "handoff": {
                        "world": WORLD, "movement": mk_mov(s_u, e_u), "disposition": {"type": "supported", "kind": "index"},
                        "evidence": [{"original_tag": "index", "source_vintage": "v1", "receipt": f"rcpt_{subj}", "receipt_digest": wit, "source_blake3": lf_id.removeprefix("lf_"), "locator": f"syn/{subj}/clause", "authority": {"fact": lf_id, "clause": "CLAUSE-basis", "status": "operative"}}],
                    },
                    "sources": [{"history_ref": subj, "interval": {"start": s_u, "end": e_u}}],
                }

            mk_pref_pct = lambda subj, s_u, e_u: {"movement": mk_mov(s_u, e_u), "source": {"history_ref": subj, "interval": {"start": s_u, "end": e_u}}, "schedule": "sched", "component": "comp", "denominator": bbl_basis}
            ingest_w("admitted_movement_spec", "mov-pct-w25", {
                "basis": mk_basis_pct("pct-curr-basis", cb_id, cb_w, cs_m, ce_m),
                "seed": {"type": "indexed", "previous_basis": mk_basis_pct("pct-prev-basis", pb_id, pb_w, ps_m, pe_m), "prior_ceiling": mk_pref_pct("pct-prior-ceil", ps_m, pe_m), "prior_rate": mk_pref_pct("pct-prior-rate", ps_m, pe_m)},
                "proposed_rate": mk_pref_pct("pct-prop-rate", cs_m, ce_m),
                "notice": {"source": {"history_ref": "pct-idx-notice", "interval": {"start": cs_m, "end": ce_m}}, "accession": "pct-idx-notice", "version": "v1", "index_year": 2025, "multiplier_mantissa": "1150000", "multiplier_source_ref": "pct-idx-notice/v1", "available_to_decider": {"at": m_adm}},
                "index_year": 2025, "reporting_utc_offset_seconds": 0, "available_to_decider": {"at": m_adm},
            })

            # Ingest Form 6 Page 700 line 9 USD facts for 2023 (earlier) and 2024 (later)
            p23_s, p23_e = _unix(2023, 1, 1), _unix(2024, 1, 1)
            pct_pub = _unix(2025, 4, 18)
            pct_avail = _unix(2025, 4, 19)
            ingest_f_act("act-pct-2023", "C001060", "fil-pct-2023", p23_s, p23_e, pct_pub, pct_src_sha)
            ingest_f_act("act-pct-2024", "C001060", "fil-pct-2024", p24_s, p24_e, pct_pub, pct_src_sha)
            cell_l9_23 = {"respondent": {"cid": "C001060"}, "form": "6", "period": {"start": p23_s, "end": p23_e}, "locator": {"type": "page_line", "page": "700", "line": "9", "column": "current-year"}}
            cell_l9_24 = {"respondent": {"cid": "C001060"}, "form": "6", "period": {"start": p24_s, "end": p24_e}, "locator": {"type": "page_line", "page": "700", "line": "9", "column": "current-year"}}
            for subj, cell, fid, act_r, cents in [
                ("ff-pct-l9-23", cell_l9_23, "fil-pct-2023", "act-pct-2023", 100_000_000),
                ("ff-pct-l9-24", cell_l9_24, "fil-pct-2024", "act-pct-2024", 101_000_000),
            ]:
                ingest_w("admitted_filing_fact", subj, {
                    "scope_tag": "w25-pct", "world": WORLD, "key": {"cell": cell, "vintage": "originally_filed"},
                    "filing_id": fid, "filing_act_ref": act_r,
                    "value": {"type": "money", "ccy": "USD", "minor": str(cents), "source_scale": 2, "reporting_scale": 2},
                    "publication_time": {"at": pct_pub}, "raw_token": str(cents // 100), "source_sha256": pct_src_sha, "extraction": lin_ext,
                    "confidentiality": [], "rights": _rights_list([pct_src_sha], terms_dig),
                    "source_restrictions": {"label": [], "rights": _rights_list([pct_src_sha], terms_dig)},
                    "available_to_decider": {"at": pct_avail}, "admission_restrictions": {"label": [], "rights": _rights_list([pct_src_sha], terms_dig)},
                })

            pct_scope = {"world": WORLD, "context": "CELL-FIL", "principal": PRINCIPAL, "observation_policy": obs_pol}
            pct_pol = {"type": "latest_as_known_at", "at": cut_unix}
            ingest_w("admitted_tariff_pct", "tpct-w25", {
                "movement_id": "mov-pct-w25",
                "rules_version": "pct-v1",
                "mapping_digest": pct_map_dig,
                "scope": pct_scope,
                "scope_tag": "w25-pct",
                "vintage_policy": pct_pol,
                "respondent": {"cid": "C001060"},
                "index_year": 2025,
                "reporting_utc_offset_seconds": 0,
                "earlier_binding": {"cell": cell_l9_23, "extraction": lin_ext},
                "later_binding": {"cell": cell_l9_24, "extraction": lin_ext},
                "earlier_filing": {"cell": cell_l9_23, "extraction": lin_ext, "source_sha256s": [pct_src_sha]},
                "later_filing": {"cell": cell_l9_24, "extraction": lin_ext, "source_sha256s": [pct_src_sha]},
                "available_to_decider": {"at": pct_avail},
                "admission_restrictions": {"label": [], "rights": _rights_list([pct_map_dig, pct_src_sha], terms_dig)},
            })
            ingest_w("admitted_tariff_pct", "tpct-missing", {
                "movement_id": "mov-pct-w25",
                "rules_version": "pct-v1",
                "mapping_digest": pct_map_dig,
                "scope": pct_scope,
                "scope_tag": "w25-pct",
                "vintage_policy": pct_pol,
                "respondent": {"cid": "C001060"},
                "index_year": 2025,
                "reporting_utc_offset_seconds": 0,
                "earlier_binding": {"cell": cell_l9_23, "extraction": lin_ext},
                "later_binding": {"cell": cell_l9_24, "extraction": lin_ext},
                "earlier_filing": None,
                "later_filing": {"cell": cell_l9_24, "extraction": lin_ext, "source_sha256s": [pct_src_sha]},
                "available_to_decider": {"at": pct_avail},
                "admission_restrictions": {"label": [], "rights": _rights_list([pct_map_dig, pct_src_sha], terms_dig)},
            })

            ex, tpct_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "tariff_pct", "--mapping-id", "tpct-w25", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_pct_f)],
                "ratebase.screen",
                {"recipe": "tariff_pct", "mapping_id": "tpct-w25", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_pct},
                None,
            )
            tpd = tpct_env.get("data", {})
            tpct_ok = (
                ex == 0
                and tpd.get("engine") == "fpline-tariff::pct::screen_pct"
                and tpd.get("status") == "screen-only"
                and tpd.get("state") == "above_threshold"
                and (tpd.get("display") or {}).get("rounding_id") == "pct.six_decimal_half_even@1"
                and (tpd.get("display") or {}).get("gap_pp") == "11.500000"
            )
            emit_step("w25.tariff_pct_above_threshold", ms, tpct_ok, "accepted", why=None if tpct_ok else f"unexpected tariff_pct: rc={ex} env={tpct_env}", exec_rec=exec_r)

            ex, tpm_env, _, exec_r, ms = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "tariff_pct", "--mapping-id", "tpct-missing", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--disclosure-use-file", str(use_pct_f)],
                "ratebase.screen",
                {"recipe": "tariff_pct", "mapping_id": "tpct-missing", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "disclosure_use": use_pct},
                None,
            )
            tpmd = tpm_env.get("data", {})
            tpm_ok = ex == 0 and tpmd.get("state") == "undecidable" and any("MissingFiledCost(Earlier)" in r for r in (tpmd.get("reasons") or []))
            emit_step("w25.tariff_pct_missing_earlier_undecidable", ms, tpm_ok, "accepted", why=None if tpm_ok else f"unexpected tariff_pct missing: rc={ex} env={tpm_env}", exec_rec=exec_r)

            # ==================================================================
            # 6. BD-038: GaussianMixture forecast.register + forecast.resolve
            # ==================================================================
            mix_comps = [{"kind": "gaussian", "weight": "0.7", "mean": "100", "std_dev": "10"}, {"kind": "atom", "weight": "0.3", "value": "120"}]
            mix_atoms = ["120"]
            f_key = f"fpline1:{WORLD}:fcst:w25:mix01:NT:g0"
            ex, freg_env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "forecast", "register", "--question-id", "Q-W25-MIX", "--respondent-id", "C001060",
                    "--target-start-unix-secs", str(_unix(2026, 9, 1)), "--law-kind", "mixture",
                    "--quantity", "page700_cos", "--unit", "USD",
                    "--components-json", json.dumps(mix_comps, separators=(",", ":")),
                    "--declared-atoms-json", json.dumps(mix_atoms, separators=(",", ":")),
                ],
                "forecast.register",
                {"question_id": "Q-W25-MIX", "respondent_id": "C001060", "target_start_unix_secs": _unix(2026, 9, 1), "law_kind": "mixture", "quantity": "page700_cos", "unit": "USD", "components": mix_comps, "declared_atoms": mix_atoms},
                f_key,
            )
            freg_id = (freg_env.get("data") or {}).get("registration_id", "")
            freg_commit = (freg_env.get("data") or {}).get("commitment_digest", "")
            freg_ok = ex == 0 and freg_id.startswith("fc_") and len(freg_commit) == 64
            emit_step("w25.forecast_gaussian_mixture_register", ms, freg_ok, "accepted", why=None if freg_ok else f"mixture register failed: rc={ex} env={freg_env}", exec_rec=exec_r)

            f_res_key = f"fpline1:{WORLD}:fcst:w25:mix01res:NT:g0"
            proof_bytes = (bytes.fromhex(freg_commit) if len(freg_commit) == 64 else b"\x00" * 32) + b"w25-tsa-receipt-proof"
            proof_hex = proof_bytes.hex()
            token_dig = _b3_hex(proof_bytes)
            trust_dig = _h("w25.tsa.trust.anchor")
            obs_src_dig = _h("w25.obs.src")
            ex, fres_env, _, exec_r, ms = cli.invoke(
                cred_path,
                [
                    "forecast", "resolve", "--registration-id", freg_id,
                    "--receipt-unix-secs", str(_unix(2026, 8, 15)),
                    "--disclosure-unix-secs", str(_unix(2026, 9, 5)),
                    "--receipt-kind", "rfc3161_tsa", "--tsa-authority", "freetsa.org",
                    "--trust-anchor-digest", trust_dig,
                    "--proof-hex", proof_hex,
                    "--receipt-token-digest", token_dig,
                    "--disclosure-locator", "ferc:f6:2026:p700",
                    "--observation-source-digest", obs_src_dig,
                    "--outcome-value", "105",
                ],
                "forecast.resolve",
                {
                    "registration_id": freg_id, "receipt_unix_secs": _unix(2026, 8, 15),
                    "disclosure_unix_secs": _unix(2026, 9, 5), "receipt_kind": "rfc3161_tsa",
                    "tsa_authority": "freetsa.org", "trust_anchor_digest": trust_dig,
                    "proof_hex": proof_hex, "receipt_token_digest": token_dig,
                    "disclosure_locator": "ferc:f6:2026:p700", "observation_source_digest": obs_src_dig,
                    "outcome_value": "105",
                },
                f_res_key,
            )
            fres_d = fres_env.get("data") or {}
            fres_ok = ex == 0 and fres_d.get("disposition") == "counted" and fres_d.get("primary_loss") is not None
            emit_step("w25.forecast_gaussian_mixture_resolve", ms, fres_ok, "accepted", why=None if fres_ok else f"mixture resolve failed: rc={ex} env={fres_env}", exec_rec=exec_r)

            # ==================================================================
            # 7. BD-039: forecast_score (CdfGrid, contrast, climatology & leak)
            # ==================================================================
            def call_fscore(req_obj: dict[str, Any]) -> tuple[int, dict[str, Any], dict[str, Any] | None, float]:
                rf = wfile(f"fscore_{req_obj['mode']}_{_h(json.dumps(req_obj, sort_keys=True))[:8]}", req_obj)
                ex_i, env_i, _, er_i, ms_i = cli.invoke(
                    cred_path,
                    ["ratebase", "screen", "run", "--recipe", "forecast_score", "--request-file", str(rf)],
                    "ratebase.screen",
                    {"recipe": "forecast_score", "request": req_obj},
                    None,
                )
                return ex_i, env_i, er_i, ms_i

            ex, cg_env, exec_r, ms = call_fscore({
                "mode": "cdf_grid_crps", "quantity": "cost", "unit": "USD",
                "nodes": ["0", "5", "10"], "cdf": ["0", "0.5", "1"], "outcome": "5",
                "certificate": {"rule_id": "trap-v1", "tail_treatment": "exact-zero", "tolerance_id": "TOL-CRPS-01", "node_count": 3, "error_bound": "0.001"},
            })
            cg_ok = ex == 0 and (cg_env.get("data") or {}).get("evaluation") == "CertifiedCdfGridCrps"
            emit_step("w25.forecast_score_cdf_grid_certified", ms, cg_ok, "accepted", why=None if cg_ok else f"unexpected cdf_grid: rc={ex} env={cg_env}", exec_rec=exec_r)

            ex, cgu_env, exec_r, ms = call_fscore({
                "mode": "cdf_grid_crps", "quantity": "cost", "unit": "USD",
                "nodes": ["0", "5", "10"], "cdf": ["0", "0.5", "1"], "outcome": "5",
            })
            cgu_ok = ex != 0 and (cgu_env.get("refusal") or {}).get("code") == "FPLINE-REF-617"
            emit_step("w25.forecast_score_cdf_grid_uncertified_refused_617", ms, cgu_ok, "refused", why=None if cgu_ok else f"expected 617: rc={ex} env={cgu_env}", exec_rec=exec_r, refusal=_refusal_obj(cgu_env))

            ex, cw_env, exec_r, ms = call_fscore({
                "mode": "contrast", "threshold": "0.0",
                "candidate": {"kind": "cdf_grid_crps", "quantity": "cost", "unit": "USD", "nodes": ["0", "5", "10"], "cdf": ["0", "0.5", "1"], "outcome": "5", "certificate": {"rule_id": "trap", "tail_treatment": "zero", "tolerance_id": "TOL-1", "node_count": 3, "error_bound": "0.5"}},
                "reference": {"kind": "cdf_grid_crps", "quantity": "cost", "unit": "USD", "nodes": ["0", "5", "10"], "cdf": ["0", "0.45", "1"], "outcome": "5", "certificate": {"rule_id": "trap", "tail_treatment": "zero", "tolerance_id": "TOL-1", "node_count": 3, "error_bound": "0.5"}},
            })
            cw_ok = ex == 0 and ((cw_env.get("data") or {}).get("contrast") or {}).get("decision") == "withheld"
            emit_step("w25.forecast_score_contrast_withheld", ms, cw_ok, "accepted", why=None if cw_ok else f"expected withheld: rc={ex} env={cw_env}", exec_rec=exec_r)

            ex, cl_env, exec_r, ms = call_fscore({
                "mode": "climatology_and_leak", "event": "index_filing",
                "history": [True, False, True, False],
                "outcomes": [True, False, True, False],
                "candidate_probs": ["1.0", "0.0", "1.0", "0.0"],
                "min_cases": 4, "refused_count": 5, "max_refusal_share": "0.1",
            })
            cld = cl_env.get("data") or {}
            cl_ok = ex == 0 and cld.get("clairvoyant_leak_flagged") is True and cld.get("refusal_gate_passed") is False and cld.get("climatology_prob") == "0.500000000000"
            emit_step("w25.forecast_score_climatology_leak_and_erefusal", ms, cl_ok, "accepted", why=None if cl_ok else f"unexpected leak/erefusal: rc={ex} env={cl_env}", exec_rec=exec_r)

            # ==================================================================
            # 8. Restart replay determinism (--as-of) + replay.verify
            # ==================================================================
            ko_anc = ko_env["anchor"]
            lcmp_anc = lcmp_env["anchor"]
            ksp_anc = ksp_env["anchor"]
            tpct_anc = tpct_env["anchor"]
            t0 = time.monotonic()
            km._stop_daemon(proc)
            proc = km._start_daemon(fplined_bin, data_dir, sock_path, cred_path, owner_cred, ci_cred)

            _, ko_post, _, _, _ = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "workpaper_kahn", "--mapping-id", "wp-w25", "--oracle-id", "ko-match", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--as-of", ko_anc, "--disclosure-use-file", str(use_wp_f)],
                "ratebase.screen",
                {"recipe": "workpaper_kahn", "mapping_id": "wp-w25", "oracle_id": "ko-match", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "as_of": ko_anc, "disclosure_use": use_wp},
                None,
            )
            _, lcmp_post, _, _, _ = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "lineage_kahn", "--mapping-id", "lin-w25", "--workpaper-id", "wp-w25", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--as-of", lcmp_anc, "--disclosure-use-file", str(use_lin_f)],
                "ratebase.screen",
                {"recipe": "lineage_kahn", "mapping_id": "lin-w25", "workpaper_id": "wp-w25", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "as_of": lcmp_anc, "disclosure_use": use_lin},
                None,
            )
            ex, relinked, _, exec_r, ms = review_lineage("lin-w25", pin=compared, history=history_id)
            emit_step("w25.form6_history_restart", ms, (
                ex == 0 and relinked.get("anchor") == lcmp_anc and relinked.get("data") == linked_data
            ), "accepted", exec_rec=exec_r)
            ex, reopened, _, exec_r, ms = review_lineage("lin-w25", "C000101", compared)
            emit_step("w25.lineage_review_restart", ms, (
                ex == 0 and reopened.get("anchor") == lcmp_anc and reopened.get("data") == detail_data
            ), "accepted", exec_rec=exec_r)
            _, ksp_post, _, _, _ = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "keystone", "--mapping-id", "ks-panel-6", "--panel", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--as-of", ksp_anc, "--disclosure-use-file", str(use_ks_f)],
                "ratebase.screen",
                {"recipe": "keystone", "mapping_id": "ks-panel-6", "panel": True, "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "as_of": ksp_anc, "disclosure_use": use_ks},
                None,
            )
            _, tpct_post, _, _, _ = cli.invoke(
                cred_path,
                ["ratebase", "screen", "run", "--recipe", "tariff_pct", "--mapping-id", "tpct-w25", "--policy-id", "pol-w25", "--cut-unix-secs", str(cut_unix), "--as-of", tpct_anc, "--disclosure-use-file", str(use_pct_f)],
                "ratebase.screen",
                {"recipe": "tariff_pct", "mapping_id": "tpct-w25", "policy_id": "pol-w25", "cut_unix_secs": cut_unix, "as_of": tpct_anc, "disclosure_use": use_pct},
                None,
            )
            det_ok = (
                (ko_post.get("data") or {}).get("oracle_conformance", {}).get("conformance_fingerprint") == oc.get("conformance_fingerprint")
                and (lcmp_post.get("data") or {}).get("comparison_digest") == lcd.get("comparison_digest")
                and (ksp_post.get("data") or {}).get("all_within_one_percent") is True
                and (tpct_post.get("data") or {}).get("screen_fingerprint") == tpd.get("screen_fingerprint")
            )
            emit_step("w25.restart_replay_determinism", (time.monotonic() - t0) * 1000.0, det_ok, "accepted", why=None if det_ok else "post-restart digest mismatch")

            ex, rv_env, _, exec_r, ms = cli.invoke(
                cred_path, ["replay", "verify"], "replay.verify", {}, None
            )
            rvd = rv_env.get("data") or {}
            rv_ok = ex == 0 and rvd.get("verified") is True and rvd.get("witness_records_verified", 0) >= 30 and rvd.get("authority_unchanged") is True
            emit_step("w25.replay_verify", ms, rv_ok, "accepted", why=None if rv_ok else f"replay verify failed: rc={ex} env={rv_env}", exec_rec=exec_r)

        except Exception as exc:
            emit_step("w25.harness_exception", 0.0, False, "refused", why=str(exc) or "runtime error")
        finally:
            if proc is not None:
                km._stop_daemon(proc)

    # Validate the staged log, then publish its run-specific crash pack before
    # the log. The old shell wrapper moved only the log and lost the pack.
    with tempfile.NamedTemporaryFile(dir=out_log.parent, prefix=".bd077_live.", delete=False) as tmp:
        staged = Path(tmp.name)
    rcpt = writer.finish_and_write(str(staged))
    raw_log = staged.read_bytes()
    expected_bins = {"fplined": fplined_dig}
    if fpline_dig is not None:
        expected_bins["fpline"] = fpline_dig
    log_dig, trace_dig = tl.validate_log_bytes(
        raw_log,
        expected_bead="BD-077",
        expected_bin_digests=expected_bins,
        log_path=str(staged),
    )
    if out_log.is_symlink() or (out_log.exists() and not out_log.is_file()):
        raise ValueError(f"unsafe log destination: {out_log}")
    if writer.records[-1]["crash_pack"] is not None:
        pack = tl.crash_pack_path(staged, rcpt["run_id"])
        final = tl.crash_pack_path(out_log, rcpt["run_id"])
        if pack.is_symlink() or not pack.is_file() or final.is_symlink() or final.exists():
            raise ValueError(f"unsafe crash pack path: {final}")
        pack.rename(final)
    staged.replace(out_log)
    if out_log.is_symlink() or not out_log.is_file():
        raise ValueError(f"published log is not a regular file: {out_log}")
    return {
        "bead": "BD-077",
        "covers": ["BD-077", "BD-076", "BD-072", "BD-073", "BD-288", "BD-080", "BD-411", "BD-084", "BD-079", "BD-038", "BD-039", "BD-048", "BD-096"],
        "verdict": rcpt["verdict"],
        "steps_total": rcpt["steps_total"],
        "steps_pass": rcpt["steps_pass"],
        "steps_fail": rcpt["steps_fail"],
        "client_transport": "fpline-cli" if fpline_bin else "unix-socket-python",
        "log_path": str(out_log),
        "log_digest": log_dig,
        "trace_digest": trace_dig,
    }


def main(argv: list[str]) -> int:
    if len(argv) < 4:
        sys.stderr.write("usage: bd077_080_079_038_live_engines.py <repo_root> <out_log> <fplined_bin> [fpline_bin]\n")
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
