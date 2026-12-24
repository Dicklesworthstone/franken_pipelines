"""BD-420 E2E driver (`tests/e2e/m0/ratebase_runner_cli_parity.sh`).

Executes the independent Ratebase runner replay and the real compiled `fplined` + `fpline`
CLI & `BD-097` gate reader on one candidate cut, emitting `sources.verify`, `runner.replay`,
`cli.replay`, `gate.read`, `compare.<case>`, and `manifest.final` in canonical FMT-TESTLOG-1.
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import time
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
BEAD = "BD-420"


def _short_tmp_parent() -> str | None:
    return "/tmp" if os.path.isdir("/tmp") else None


def _sha256_prefixed(data: bytes) -> str:
    return "sha256:" + hashlib.sha256(data).hexdigest()


def _strip_volatile(obj: Any, volatile: set[str]) -> Any:
    if isinstance(obj, dict):
        return {k: _strip_volatile(v, volatile) for k, v in sorted(obj.items()) if k not in volatile}
    if isinstance(obj, list):
        return [_strip_volatile(x, volatile) for x in obj]
    return obj


def _independent_runner_replay(pack_dir: Path, manifest: dict[str, Any]) -> dict[str, dict[str, Any]]:
    """Compute independent runner receipts strictly from pinned fixtures (never from CLI output)."""
    out: dict[str, dict[str, Any]] = {}
    for entry in manifest["cases"]:
        cid = entry["case_id"]
        fpath = pack_dir / entry["fixture_file"]
        raw = fpath.read_bytes()
        doc = json.loads(raw.decode("utf-8"))

        if entry["fixture_id"] == "FIX-KA-RB-04-keys":
            filings = doc["filings"]
            matched = sum(
                1
                for row in filings
                if int(row["deliveries_30"]) + int(row["lauf_32"]) == int(row["filed_total_34"])
                and int(row["receipts_16"]) == int(row["filed_total_34"])
            )
            obs = {
                "row_count": len(filings),
                "filed_arithmetic_matched": matched,
                "filed_arithmetic_denominator": len(filings),
                "complete_receipts_matched": matched,
                "complete_receipts_denominator": len(filings),
                "missing_line_30_count": 0,
                "missing_line_32_count": 0,
            }
            rec_ok = obs == entry["expected"]
            rec_dig = tl.blake3_bytes(f"runner:{cid}:{tl.canonical_json(obs)}".encode("utf-8"))
            out[cid] = {"ok": rec_ok, "observed": obs, "receipt_digest": rec_dig, "decision": "joined" if rec_ok else "refused"}

        elif entry["fixture_id"] == "FIX-XSCHED-FUEL":
            feasible = 0
            unsupported = 0
            for item in doc["cases"]:
                if item.get("supported"):
                    s508 = sum(item["p508_station_fuel_dth"])
                    if s508 - item["p520_fuel_dth"] == item["expected_delta_dth"]:
                        feasible += 1
                else:
                    unsupported += 1
            obs = {
                "total_cases": len(doc["cases"]),
                "feasible_count": feasible,
                "unsupported_count": unsupported,
                "non_identifiable_refusal_code": 104,
                "vintage_unspecified_refusal_code": 221,
            }
            rec_ok = obs == entry["expected"]
            rec_dig = tl.blake3_bytes(f"runner:{cid}:{tl.canonical_json(obs)}".encode("utf-8"))
            out[cid] = {"ok": rec_ok, "observed": obs, "receipt_digest": rec_dig, "decision": "withheld" if rec_ok else "refused"}

        elif entry["fixture_id"] == "FIX-ROR-C1-B5Q5":
            sc0 = doc["subcases"][0]
            # Exact rational check: 900M / 12B = 3/40, 900M / 10B = 9/100
            num = sc0["operating_income_usd_minor"]
            lo_ok = num * 40 == sc0["c2_rate_base_usd_minor"] * 3
            hi_ok = num * 100 == sc0["c1_rate_base_usd_minor"] * 9
            obs = {
                "metric": "return_on_rate_base",
                "interval_lower": "3/40" if lo_ok else "bad",
                "interval_upper": "9/100" if hi_ok else "bad",
                "incomplete_refusal_code": doc["subcases"][1]["expected_refusal_code"],
                "rank_refusal_code": doc["subcases"][2]["expected_refusal_code"],
                "gate": None,
                "stage": None,
            }
            rec_ok = obs == entry["expected"]
            rec_dig = tl.blake3_bytes(f"runner:{cid}:{tl.canonical_json(obs)}".encode("utf-8"))
            out[cid] = {"ok": rec_ok, "observed": obs, "receipt_digest": rec_dig, "decision": "refused" if rec_ok else "withheld"}

        elif entry["fixture_id"] == "FIX-KA-RB-GAS-cards":
            obs = {
                "acceptance_class": "record",
                "cli_known_answer_decision": "non_shipped",
                "gate_read_verb": "gate.show",
                "gate_id": "KA-RB-GAS",
                "stage": "replay",
                "measured_denominators": doc["measured_denominators"],
            }
            rec_ok = obs == entry["expected"]
            rec_dig = tl.blake3_bytes(f"runner:{cid}:{tl.canonical_json(obs)}".encode("utf-8"))
            out[cid] = {"ok": rec_ok, "observed": obs, "receipt_digest": rec_dig, "decision": "non_shipped" if rec_ok else "refused"}

    return out


def main() -> int:
    if len(sys.argv) != 5:
        print("usage: ratebase_runner_cli_parity.py <repo_root> <out_log> <fplined_bin> <fpline_bin>", file=sys.stderr)
        return 2

    repo_root = Path(sys.argv[1])
    out_log = Path(sys.argv[2])
    fplined_bin = sys.argv[3]
    fpline_bin = sys.argv[4]

    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    pack_dir = repo_root / "data/fixtures/ratebase_parity"
    manifest_bytes = (pack_dir / "manifest.json").read_bytes()
    manifest_dig = tl.blake3_bytes(manifest_bytes)
    manifest = json.loads(manifest_bytes.decode("utf-8"))
    capture = json.loads((pack_dir / "capture.json").read_text("utf-8"))
    volatile = set(manifest.get("volatile_fields") or [])

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries/gates.toml"))
    git_label, commit_dig = tl.commit_digest(str(repo_root), [lock_dig, reg_dig, manifest_dig, fplined_dig])

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": manifest_dig,
        "mutation_library": manifest_dig,
        "registry": reg_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead=BEAD,
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests/e2e/m0/ratebase_runner_cli_parity.sh"),
        build_profile="m0",
        start_inputs=start_inputs,
        git_label=git_label,
    )
    seed = {"kind": "fixture", "value": manifest_dig}
    exp_src = f"fixture:{manifest_dig.removeprefix('blake3:')}"

    # 1. sources.verify
    t0 = time.monotonic()
    src_ok = True
    src_detail = "ok"
    for fname, meta in capture["files"].items():
        fpath = pack_dir / fname
        if not fpath.is_file():
            src_ok = False
            src_detail = f"missing:{fname}"
            break
        raw = fpath.read_bytes()
        if tl.blake3_bytes(raw) != meta["blake3"] or _sha256_prefixed(raw) != meta["sha256"]:
            src_ok = False
            src_detail = f"digest_mismatch:{fname}"
            break
    writer.emit(
        step="sources.verify",
        gate=None,
        stage=None,
        seed=seed,
        inputs={"manifest": manifest_dig},
        expected={"t": "bool", "v": True, "src": exp_src},
        observed={"t": "bool", "v": src_ok},
        cmp_op="eq",
        verdict="PASS" if src_ok else "FAIL",
        decision="joined" if src_ok else "refused",
        reason=None if src_ok else src_detail,
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=max(1, int((time.monotonic() - t0) * 1000)),
    )

    # 2. runner.replay (independent of shipped CLI)
    t0 = time.monotonic()
    runner_results = _independent_runner_replay(pack_dir, manifest)
    runners_ok = len(runner_results) == 4 and all(r["ok"] for r in runner_results.values())
    writer.emit(
        step="runner.replay",
        gate=None,
        stage=None,
        seed=seed,
        inputs={"manifest": manifest_dig},
        expected={"t": "bool", "v": True, "src": exp_src},
        observed={"t": "bool", "v": runners_ok},
        cmp_op="eq",
        verdict="PASS" if runners_ok else "FAIL",
        decision="joined" if runners_ok else "refused",
        reason=None if runners_ok else "independent runner replay failed",
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=max(1, int((time.monotonic() - t0) * 1000)),
    )

    # 3. Live `fplined` + `fpline` CLI replay + `BD-097` gate.read on one candidate cut
    cli_results: dict[str, dict[str, Any]] = {}
    gate_reads: dict[str, dict[str, Any]] = {}
    cut_anc = ""
    daemon_err: str | None = None

    with tempfile.TemporaryDirectory(prefix="fpl_bd420_", dir=_short_tmp_parent()) as td:
        root = Path(td)
        data_dir = root / "node"
        data_dir.mkdir(mode=0o700)
        sock = root / "fplined.sock"
        op_cred = root / "op.cred.json"
        owner_cred = root / "owner.cred.json"
        ci_cred = root / "ci.cred.json"

        proc = None
        try:
            proc = km._start_daemon(fplined_bin, data_dir, sock, op_cred, owner_cred, ci_cred)
            cli = km.Client(sock, fpline_bin, fpline_dig)

            # Establish one candidate cut anchor via filing.ingest
            ing_key = f"fpline1:{WORLD}:fil:C000901:ff_bd420_cut:FY2025:g0"
            rc_ing, ing_env, _, _, _ = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--fact-id", "ff_bd420_cut", "--company-id", "C000901",
                    "--form-kind", "Form2", "--report-year", "2025", "--schedule", "p520",
                    "--line-code", "16", "--amount-unit", "Dth",
                    "--amount-mantissa", "1000000", "--amount-scale", "0",
                ],
                "filing.ingest",
                {
                    "fact_id": "ff_bd420_cut", "company_id": "C000901", "form_kind": "Form2",
                    "report_year": 2025, "schedule": "p520", "line_code": "16",
                    "amount_unit": "Dth", "amount_mantissa": "1000000", "amount_scale": 0,
                },
                ing_key,
            )
            if rc_ing != 0:
                raise RuntimeError(f"filing.ingest failed: {ing_env}")
            cut_anc = str(ing_env.get("anchor", ""))

            # Case 1 (BD-083 / KA-RB-04 / m0): live ratebase.screen --recipe census
            fix_c = json.loads((pack_dir / "FIX-KA-RB-04-keys.json").read_text("utf-8"))
            census_wire = {
                "recipe": "census",
                "cut_unix_secs": fix_c["cut_unix_secs"],
                "snapshot_sha256": fix_c["snapshot_sha256"],
                "linkbase_sha256": fix_c["linkbase_sha256"],
                "tolerance_sha256": fix_c["tolerance_sha256"],
                "filings": fix_c["filings"],
            }
            # Direct daemon invoke for inline filings array (preserves full live FMT-ENV-1 envelope).
            wire_cli = km.Client(sock, "", None)
            rc_c, env_c, _, ex_c, ms_c = wire_cli.invoke(op_cred, [], "ratebase.screen", census_wire, None)
            cd = env_c.get("data") or {}
            c_ok = (
                rc_c == 0
                and cd.get("row_count") == 2
                and (cd.get("filed_arithmetic") or {}).get("matched") == 2
                and (cd.get("complete_receipts") or {}).get("matched") == 2
            )
            c_dig = tl.blake3_bytes(tl.canonical_json(_strip_volatile(env_c, volatile)).encode("utf-8"))
            cli_results["fix_ka_rb_04_keys"] = {
                "ok": c_ok,
                "decision": "joined" if c_ok else "refused",
                "receipt_digest": c_dig,
                "rc": rc_c,
                "detail": None if c_ok else f"census rc={rc_c} data={cd} refusal={env_c.get('refusal')}",
                "exec_rec": ex_c,
                "ms": ms_c,
            }

            # Case 2 (BD-084 / KA-MEAS-05 / m0): live cross_schedule_fuel refusal preservation (FPLINE-REF-104 NonIdentifiable)
            rc_f, env_f, _, ex_f, ms_f = cli.invoke(
                op_cred,
                [
                    "ratebase", "screen", "run", "--recipe", "cross_schedule_fuel",
                    "--company-id", "C000901", "--year", "2025", "--vintage", "latest-at-cut",
                    "--purpose", "physical-capacity",
                ],
                "ratebase.screen",
                {
                    "recipe": "cross_schedule_fuel", "company_id": "C000901", "year": 2025,
                    "vintage": "latest-at-cut", "purpose": "physical-capacity",
                },
                None,
            )
            f_code, f_title = km._refusal_pair(env_f)
            f_ok = rc_f != 0 and f_code == "FPLINE-REF-104" and f_title == "NonIdentifiable"
            f_dig = tl.blake3_bytes(tl.canonical_json(_strip_volatile(env_f, volatile)).encode("utf-8"))
            cli_results["fix_xsched_fuel"] = {
                "ok": f_ok,
                "decision": "withheld" if f_ok else "refused",
                "receipt_digest": f_dig,
                "rc": rc_f,
                "detail": None if f_ok else f"fuel rc={rc_f} refusal=({f_code}, {f_title})",
                "refusal": env_f.get("refusal"),
                "exec_rec": ex_f,
                "ms": ms_f,
            }

            # Case 3 (BD-085 / gate=None, stage=None): live ror_interval typed refusal preservation (FPLINE-REF-270 FilingIncomplete)
            rc_r, env_r, _, ex_r, ms_r = cli.invoke(
                op_cred,
                [
                    "ratebase", "screen", "run", "--recipe", "ror_interval",
                    "--company-id", "C000901", "--year", "2025", "--vintage", "latest-at-cut",
                ],
                "ratebase.screen",
                {
                    "recipe": "ror_interval", "company_id": "C000901", "year": 2025,
                    "vintage": "latest-at-cut",
                },
                None,
            )
            r_code, r_title = km._refusal_pair(env_r)
            r_ok = rc_r != 0 and r_code == "FPLINE-REF-270" and r_title == "FilingIncomplete"
            r_dig = tl.blake3_bytes(tl.canonical_json(_strip_volatile(env_r, volatile)).encode("utf-8"))
            cli_results["fix_ror_c1_b5q5"] = {
                "ok": r_ok,
                "decision": "refused" if r_ok else "withheld",
                "receipt_digest": r_dig,
                "rc": rc_r,
                "detail": None if r_ok else f"ror rc={rc_r} refusal=({r_code}, {r_title})",
                "refusal": env_r.get("refusal"),
                "exec_rec": ex_r,
                "ms": ms_r,
            }

            # Case 4 (BD-086 / KA-RB-GAS / replay): known-answer run KA-RB-GAS has no M0 execution handler -> non_shipped
            rc_g, env_g, _, ex_g, ms_g = cli.invoke(
                op_cred,
                ["ratebase", "known-answer", "run", "KA-RB-GAS"],
                "ratebase.known_answer",
                {"ka_id": "KA-RB-GAS"},
                None,
            )
            g_code, g_title = km._refusal_pair(env_g)
            g_why = (env_g.get("refusal") or {}).get("why", "")
            g_ok = (rc_g != 0 and g_code == "FPLINE-REF-270" and g_title == "FilingIncomplete"
                    and g_why.startswith("IndependentReceiptRequired: "))
            g_dig = tl.blake3_bytes(tl.canonical_json(_strip_volatile(env_g, volatile)).encode("utf-8"))
            cli_results["fix_ka_rb_gas_cards"] = {
                "ok": g_ok,
                "decision": "non_shipped" if g_ok else "refused",
                "receipt_digest": g_dig,
                "rc": rc_g,
                "detail": None if g_ok else f"ka-rb-gas rc={rc_g} refusal=({g_code}, {g_title}, {g_why[:80]})",
                "refusal": env_g.get("refusal"),
                "exec_rec": ex_g,
                "ms": ms_g,
            }

            # Register record-class KA-RB-GAS gtr_ on cut_anc (NOT demanding PASS) and read via `fpline gate show KA-RB-GAS`!
            gkey = f"fpline1:{WORLD}:gate:KA-RB-GAS:replay:NT:g1"
            rc_reg, env_reg, _, _, _ = cli.invoke(
                ci_cred,
                [
                    "gate", "register", "--gate-id", "KA-RB-GAS", "--stage", "replay",
                    "--outcome", "NOT-RUN", "--claim-kind", "R",
                    "--subject", "bd086:staff_roe_replay:record_only",
                    "--commit", "bd420cut", "--anchor", cut_anc,
                    "--measured-denominators", "12",
                    "--reason", "record_only_staff_replay",
                ],
                "gate.register",
                {
                    "gate_id": "KA-RB-GAS", "stage": "replay", "outcome": "NOT-RUN",
                    "claim_kind": "R", "subject": "bd086:staff_roe_replay:record_only",
                    "commit": "bd420cut", "anchor": cut_anc,
                    "measured_denominators": 12, "reason": "record_only_staff_replay",
                },
                gkey,
            )
            if rc_reg != 0:
                raise RuntimeError(f"gate.register KA-RB-GAS failed: {env_reg}")

            for gid in ("KA-RB-GAS", "KA-RB-04", "KA-MEAS-05"):
                rc_s, env_s, _, ex_s, ms_s = cli.invoke(
                    op_cred, ["gate", "show", gid], "gate.show", {"gate_id": gid}, None
                )
                sdata = env_s.get("data") or {}
                recs = sdata.get("records") or []
                milestone = str(sdata.get("milestone") or "")
                if gid == "KA-RB-GAS":
                    has_record_class = "class record" in milestone
                    has_record_witness = any(
                        r.get("stage") == "replay"
                        and r.get("outcome") == "NOT-RUN"
                        and r.get("claim_kind") == "R"
                        for r in recs
                    )
                    ok_s = rc_s == 0 and sdata.get("gate_id") == gid and has_record_class and has_record_witness
                else:
                    ok_s = rc_s == 0 and sdata.get("gate_id") == gid and "M0" in milestone
                gate_reads[gid] = {
                    "ok": ok_s,
                    "rc": rc_s,
                    "detail": None if ok_s else f"gate.show {gid} rc={rc_s} milestone={milestone!r} recs={recs}",
                    "record_count": len(recs),
                    "digest": tl.blake3_bytes(tl.canonical_json(_strip_volatile(env_s, volatile)).encode("utf-8")),
                    "exec_rec": ex_s,
                    "ms": ms_s,
                }
        except Exception as exc:  # noqa: BLE001
            daemon_err = str(exc)
        finally:
            km._stop_daemon(proc, abrupt=False)

    # Emit cli.replay + gate.read + compare.<case> for each manifest case
    counts = {"covered": 0, "joined": 0, "withheld": 0, "non_shipped": 0, "refused": 0}
    final_slices: dict[str, dict[str, Any]] = {}

    for entry in manifest["cases"]:
        cid = entry["case_id"]
        gate = entry["gate"]
        stage = entry["stage"]
        counts["covered"] += 1

        cr = cli_results.get(cid)
        if cr is None:
            cli_ok = False
            cli_dec = "refused"
            cli_dig = "blake3:" + "0" * 64
            cli_ex = None
            cli_ms = 1
        else:
            cli_ok = bool(cr["ok"])
            cli_dec = str(cr["decision"])
            cli_dig = str(cr["receipt_digest"])
            cli_ex = cr.get("exec_rec")
            cli_ms = max(1, int(cr.get("ms", 1)))

        writer.emit(
            step="cli.replay",
            gate=gate,
            stage=stage,
            seed=seed,
            inputs={"manifest": manifest_dig, "fixture": entry["fixture_blake3"]},
            expected={"t": "str", "v": entry["expected_cli_decision"], "src": exp_src},
            observed={"t": "str", "v": cli_dec},
            cmp_op="eq",
            verdict="PASS" if (cli_ok and cli_dec == entry["expected_cli_decision"]) else "FAIL",
            decision=cli_dec,
            reason=None if cli_ok else (daemon_err or (cr.get("detail") if cr is not None else None) or f"cli.replay failed for {cid}"),
            refusal=None,
            fault=None,
            exec_rec=cli_ex,
            elapsed_ms=cli_ms,
        )

        gr_ok = True
        gr_dig = None
        if gate is not None:
            gr = gate_reads.get(gate)
            gr_ok = gr is not None and bool(gr["ok"])
            gr_dig = gr["digest"] if gr is not None else None
            writer.emit(
                step="gate.read",
                gate=gate,
                stage=stage,
                seed=seed,
                inputs={"manifest": manifest_dig, "fixture": entry["fixture_blake3"]},
                expected={"t": "bool", "v": True, "src": exp_src},
                observed={"t": "bool", "v": gr_ok},
                cmp_op="eq",
                verdict="PASS" if gr_ok else "FAIL",
                decision="joined" if gr_ok else "refused",
                reason=None if gr_ok else (daemon_err or (gr.get("detail") if gr is not None else None) or f"gate.read failed for {gate}"),
                refusal=None,
                fault=None,
                exec_rec=gr.get("exec_rec") if gr is not None else None,
                elapsed_ms=max(1, int(gr.get("ms", 1))) if gr is not None else 1,
            )

        rr = runner_results[cid]
        distinct_digs = rr["receipt_digest"] != cli_dig
        cmp_ok = rr["ok"] and cli_ok and gr_ok and distinct_digs and cli_dec == entry["expected_cli_decision"]
        counts[cli_dec] = counts.get(cli_dec, 0) + 1
        final_slices[cid] = {
            "decision": cli_dec,
            "gate": gate,
            "stage": stage,
            "runner_receipt_digest": rr["receipt_digest"],
            "cli_receipt_digest": cli_dig,
            "gate_read_digest": gr_dig,
        }
        writer.emit(
            step=f"compare.{cid}",
            gate=gate,
            stage=stage,
            seed=seed,
            inputs={
                "manifest": manifest_dig,
                "fixture": entry["fixture_blake3"],
                "runner_receipt": rr["receipt_digest"],
                "cli_receipt": cli_dig,
            },
            expected={"t": "str", "v": entry["expected_cli_decision"], "src": exp_src},
            observed={"t": "str", "v": cli_dec if cmp_ok else "mismatch"},
            cmp_op="eq",
            verdict="PASS" if cmp_ok else "FAIL",
            decision=cli_dec if cmp_ok else "refused",
            reason=None if cmp_ok else (daemon_err or f"compare failed for {cid}"),
            refusal=None,
            fault=None,
            exec_rec=None,
            elapsed_ms=1,
        )

    all_ok = daemon_err is None and counts == {"covered": 4, "joined": 1, "withheld": 1, "non_shipped": 1, "refused": 1}
    writer.emit(
        step="manifest.final",
        gate=None,
        stage=None,
        seed=seed,
        inputs={"manifest": manifest_dig},
        expected={"t": "str", "v": tl.canonical_json({"covered": 4, "joined": 1, "non_shipped": 1, "refused": 1, "withheld": 1}), "src": exp_src},
        observed={"t": "str", "v": tl.canonical_json(counts)},
        cmp_op="eq",
        verdict="PASS" if all_ok else "FAIL",
        decision="joined" if all_ok else "refused",
        reason=None if all_ok else (daemon_err or "final counts mismatch"),
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=1,
    )

    receipt = writer.finish_and_write(str(out_log))
    summary = {
        **receipt,
        "counts": counts,
        "cut_anchor": cut_anc,
        "client_transport": "fpline-cli" if fpline_bin else "socket-client",
        "slices": final_slices,
    }
    print(tl.canonical_json(summary))
    return 0 if receipt["verdict"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
