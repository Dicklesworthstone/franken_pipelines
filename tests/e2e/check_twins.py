"""BD-116 (`IW-10`) live E2E driver (`tests/e2e/check_twins.sh`).

Runs real compiled `fplined` (+ `fpline` when FPLINE_BIN is set) proving:
  1. Authorize-first (`repair.check` without RepairAdmin refuses 306 with zero preconditions[]).
  2. Non-claiming key check (`repair.check --key K1` ready -> `repair.prepare --key K1` succeeds).
  3. Would-be 560 reported as a failing precondition without raising (`repair.check --key K1` diff body).
  4. Multi-fail `check` report & `prepare` `also_failing[]` on both `repair` and `packet`.
  5. Seeded anchor advance invalidates checked witness -> `561 StaleAnchor` with typed `anchor.show` fix.
  6. `replay.bundle.check` -> `replay.bundle.prepare` parity + stale anchor check.
  7. `effect.check` Q-AGENT-04 (`FIX-SIM-1`): ready + bound `effect.prepare`, `402 FloorRemoval`,
     `302 SessionTainted` auth-first (zero preconditions[]), and hidden-dependency `indeterminate`.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import sys
import tempfile
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
BEAD = "BD-116"
GATE = "GATE-CHECK-01"


def _short_tmp_parent() -> str | None:
    return "/tmp" if os.path.isdir("/tmp") else None


def main() -> int:
    if len(sys.argv) != 5:
        print("usage: check_twins.py <repo_root> <out_log> <fplined_bin> <fpline_bin>", file=sys.stderr)
        return 2

    repo_root = Path(sys.argv[1])
    out_log = Path(sys.argv[2])
    fplined_bin = sys.argv[3]
    fpline_bin = sys.argv[4]

    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries/verbs.toml"))
    cat_dig = tl.blake3_file(str(repo_root / "crates/fpline-cli/catalog/verbs.toml"))
    git_label, commit_dig = tl.commit_digest(str(repo_root), [lock_dig, reg_dig, cat_dig, fplined_dig])

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": cat_dig,
        "mutation_library": cat_dig,
        "registry": reg_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead=BEAD,
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests/e2e/check_twins.sh"),
        build_profile="m0",
        start_inputs=start_inputs,
        git_label=git_label,
    )
    seed = {"kind": "fixture", "value": cat_dig}
    exp_src = f"fixture:{cat_dig.removeprefix('blake3:')}"

    steps_recorded: list[tuple[str, bool, str, str | None, dict[str, Any] | None, float, dict[str, Any] | None]] = []

    def rec(
        step: str,
        ok: bool,
        decision: str,
        reason: str | None = None,
        exec_rec: dict[str, Any] | None = None,
        ms: float = 1.0,
        refusal: dict[str, Any] | None = None,
    ) -> None:
        bounded: str | None = None
        if not ok:
            raw_reason = (reason or f"{step} failed").strip() or f"{step} failed"
            print(f"[BD-116 FAIL] {step}: {raw_reason}", file=sys.stderr)
            encoded = raw_reason.encode("utf-8")
            if len(encoded) > 450:
                bounded = encoded[:447].decode("utf-8", errors="ignore") + "..."
            else:
                bounded = raw_reason
        steps_recorded.append((step, ok, decision, bounded, exec_rec, max(1.0, ms), refusal))

    daemon_err: str | None = None
    with tempfile.TemporaryDirectory(prefix="fpl_bd116_", dir=_short_tmp_parent()) as td:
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

            # Seed initial anchor anc_before via filing.ingest
            ing1_key = f"fpline1:{WORLD}:fil:C000118:fact_bd116_a:FY2025:g0"
            rc_i1, env_i1, _, _, _ = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--fact-id", "fact_bd116_a", "--company-id", "C000118",
                    "--form-kind", "Form2", "--report-year", "2025", "--schedule", "p520",
                    "--line-code", "16", "--amount-unit", "Dth",
                    "--amount-mantissa", "1000", "--amount-scale", "0",
                ],
                "filing.ingest",
                {
                    "fact_id": "fact_bd116_a", "company_id": "C000118", "form_kind": "Form2",
                    "report_year": 2025, "schedule": "p520", "line_code": "16",
                    "amount_unit": "Dth", "amount_mantissa": "1000", "amount_scale": 0,
                },
                ing1_key,
            )
            if rc_i1 != 0:
                raise RuntimeError(f"initial filing.ingest failed: {env_i1}")
            anc_before = str(env_i1.get("anchor", ""))

            # 1. auth_first: non-repair-admin owner credential calling repair.check refuses 306 with zero preconditions[]
            rc, env, _, ex, ms = cli.invoke(
                owner_cred,
                ["repair", "check", "--context", "CELL-FIL"],
                "repair.check",
                {"context": "CELL-FIL"},
                None,
            )
            r_code, r_title = km._refusal_pair(env)
            ok = rc != 0 and r_code == "FPLINE-REF-306" and "preconditions" not in (env.get("data") or {})
            rec("repair.auth_first", ok, "refused", None if ok else f"rc={rc} ref=({r_code},{r_title}) env={env}", ex, ms, {"code": r_code, "title": r_title} if r_code else None)

            # 2. repair.check --key K1 -> ready=true, bound repair.prepare action, key unclaimed!
            rep_k1 = f"fpline1:{WORLD}:rep:C000118:bd116_k1:FY2025:g0"
            rc, env, _, ex, ms = cli.invoke(
                op_cred,
                ["repair", "check", "--context", "CELL-FIL"],
                "repair.check",
                {"context": "CELL-FIL"},
                rep_k1,
            )
            d = env.get("data") or {}
            acts = env.get("next_actions") or []
            ok = (
                rc == 0
                and d.get("ready") is True
                and d.get("anchor") == anc_before
                and isinstance(d.get("preconditions"), list)
                and all(p.get("status") == "pass" for p in d["preconditions"])
                and any(a.get("verb_id") == "repair.prepare" for a in acts)
            )
            rec("repair.check_ready_unclaimed", ok, "ready" if ok else "refused", None if ok else f"rc={rc} env={env}", ex, ms)

            # 3. repair multi-fail check + prepare also_failing[] (invalid context + stale expect_anchor)
            rc_c, env_c, _, ex_c, ms_c = cli.invoke(
                op_cred,
                ["repair", "check", "--context", "CELL-BOGUS", "--expect-anchor", "anc_0000000000000000"],
                "repair.check",
                {"context": "CELL-BOGUS", "expect_anchor": "anc_0000000000000000"},
                None,
            )
            pcs_c = (env_c.get("data") or {}).get("preconditions") or []
            c_ok = (
                rc_c == 0
                and (env_c.get("data") or {}).get("ready") is False
                and any(p.get("guard") == "G-FILE" and p.get("code") == "FPLINE-REF-201" for p in pcs_c)
                and any(p.get("guard") == "G-TIME" and p.get("code") == "FPLINE-REF-561" for p in pcs_c)
            )
            rec("repair.check_multi_fail", c_ok, "not_ready" if c_ok else "refused", None if c_ok else f"rc={rc_c} env={env_c}", ex_c, ms_c)

            rep_k_mf = f"fpline1:{WORLD}:rep:C000118:bd116_mf:FY2025:g0"
            rc_p, env_p, _, ex_p, ms_p = cli.invoke(
                op_cred,
                ["repair", "prepare", "--context", "CELL-BOGUS", "--expect-anchor", "anc_0000000000000000"],
                "repair.prepare",
                {"context": "CELL-BOGUS", "expect_anchor": "anc_0000000000000000"},
                rep_k_mf,
            )
            p_code, p_title = km._refusal_pair(env_p)
            also = (env_p.get("refusal") or {}).get("also_failing") or []
            p_ok = rc_p != 0 and p_code == "FPLINE-REF-201" and any(a.get("code") == "FPLINE-REF-561" for a in also)
            rec("repair.prepare_also_failing", p_ok, "refused", None if p_ok else f"rc={rc_p} env={env_p}", ex_p, ms_p, {"code": p_code, "title": p_title} if p_code else None)

            # 4. packet multi-fail check + prepare also_failing[] (invalid CID + 307 FlagAssertion wording)
            rc_pc, env_pc, _, ex_pc, ms_pc = cli.invoke(
                op_cred,
                ["packet", "check", "--kind", "ratebase", "--cid", "BAD", "--summary-note", "The rate is in effect."],
                "packet.check",
                {"kind": "ratebase", "company_id": "BAD", "summary_note": "The rate is in effect."},
                None,
            )
            pcs_pc = (env_pc.get("data") or {}).get("preconditions") or []
            pc_ok = (
                rc_pc == 0
                and (env_pc.get("data") or {}).get("ready") is False
                and any(p.get("guard") == "G-UU" and p.get("code") == "FPLINE-REF-201" for p in pcs_pc)
                and any(p.get("guard") == "G-LEGAL" and p.get("code") == "FPLINE-REF-307" for p in pcs_pc)
                and any(p.get("guard") == "G-FILE" and p.get("status") == "indeterminate" for p in pcs_pc)
            )
            rec("packet.check_multi_fail", pc_ok, "not_ready" if pc_ok else "refused", None if pc_ok else f"rc={rc_pc} env={env_pc}", ex_pc, ms_pc)

            pkt_k_mf = f"fpline1:{WORLD}:pkt:C000118:bd116_mf:FY2025:g0"
            rc_pp, env_pp, _, ex_pp, ms_pp = cli.invoke(
                op_cred,
                ["packet", "prepare", "--kind", "ratebase", "--cid", "BAD", "--summary-note", "The rate is in effect."],
                "packet.prepare",
                {"kind": "ratebase", "company_id": "BAD", "summary_note": "The rate is in effect."},
                pkt_k_mf,
            )
            pp_code, pp_title = km._refusal_pair(env_pp)
            pp_also = (env_pp.get("refusal") or {}).get("also_failing") or []
            pp_ok = rc_pp != 0 and pp_code == "FPLINE-REF-201" and any(a.get("code") == "FPLINE-REF-307" for a in pp_also)
            rec("packet.prepare_also_failing", pp_ok, "refused", None if pp_ok else f"rc={rc_pp} env={env_pp}", ex_pp, ms_pp, {"code": pp_code, "title": pp_title} if pp_code else None)

            # 5. Seeded anchor advance invalidates checked witness anc_before -> 561 StaleAnchor with typed anchor.show fix
            ing2_key = f"fpline1:{WORLD}:fil:C000118:fact_bd116_b:FY2025:g0"
            rc_i2, env_i2, _, _, _ = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--fact-id", "fact_bd116_b", "--company-id", "C000118",
                    "--form-kind", "Form2", "--report-year", "2025", "--schedule", "p520",
                    "--line-code", "30", "--amount-unit", "Dth",
                    "--amount-mantissa", "900", "--amount-scale", "0",
                ],
                "filing.ingest",
                {
                    "fact_id": "fact_bd116_b", "company_id": "C000118", "form_kind": "Form2",
                    "report_year": 2025, "schedule": "p520", "line_code": "30",
                    "amount_unit": "Dth", "amount_mantissa": "900", "amount_scale": 0,
                },
                ing2_key,
            )
            if rc_i2 != 0:
                raise RuntimeError(f"second filing.ingest failed: {env_i2}")
            anc_after = str(env_i2.get("anchor", ""))
            if anc_after == anc_before:
                raise RuntimeError(f"anchor failed to advance: {anc_before}")

            rep_k_stale = f"fpline1:{WORLD}:rep:C000118:bd116_stale:FY2025:g0"
            rc_st, env_st, _, ex_st, ms_st = cli.invoke(
                op_cred,
                ["repair", "prepare", "--context", "CELL-FIL", "--expect-anchor", anc_before],
                "repair.prepare",
                {"context": "CELL-FIL", "expect_anchor": anc_before},
                rep_k_stale,
            )
            st_code, st_title = km._refusal_pair(env_st)
            st_fixes = (env_st.get("refusal") or {}).get("fix") or []
            st_ok = (
                rc_st == 6
                and st_code == "FPLINE-REF-561"
                and st_title == "StaleAnchor"
                and any(a.get("verb_id") == "anchor.show" for a in st_fixes)
            )
            rec("witness.stale_561_refresh_action", st_ok, "refused", None if st_ok else f"rc={rc_st} env={env_st}", ex_st, ms_st, {"code": st_code, "title": st_title} if st_code else None)

            # 6. replay.bundle.check -> replay.bundle.prepare live parity + also_failing[]
            erb_k1 = f"fpline1:{WORLD}:erb:C000118:bd116_e1:FY2025:g0"
            rc_ec, env_ec, _, ex_ec, ms_ec = cli.invoke(
                op_cred,
                ["replay", "bundle", "check", "--anchor", anc_after, "--class", "decode"],
                "replay.bundle.check",
                {"anchor": anc_after, "class": "decode"},
                erb_k1,
            )
            ec_acts = env_ec.get("next_actions") or []
            ec_ok = (
                rc_ec == 0
                and (env_ec.get("data") or {}).get("ready") is True
                and any(
                    a.get("verb_id") == "replay.bundle.prepare"
                    and (a.get("args") or {}).get("anchor") == anc_after
                    for a in ec_acts
                )
            )
            rec("replay_bundle.check_ready", ec_ok, "ready" if ec_ok else "refused", None if ec_ok else f"rc={rc_ec} env={env_ec}", ex_ec, ms_ec)

            rc_ep, env_ep, _, ex_ep, ms_ep = cli.invoke(
                op_cred,
                ["replay", "bundle", "prepare", "--anchor", anc_after, "--class", "decode"],
                "replay.bundle.prepare",
                {"anchor": anc_after, "class": "decode"},
                erb_k1,
            )
            ep_ok = rc_ep == 0 and bool((env_ep.get("data") or {}).get("erb_id"))
            rec("replay_bundle.prepare_after_check", ep_ok, "prepared" if ep_ok else "refused", None if ep_ok else f"rc={rc_ep} env={env_ep}", ex_ep, ms_ep)

            erb_k_mf = f"fpline1:{WORLD}:erb:C000118:bd116_mf:FY2025:g0"
            rc_emf, env_emf, _, ex_emf, ms_emf = cli.invoke(
                op_cred,
                ["replay", "bundle", "prepare", "--anchor", anc_before, "--class", "bogus"],
                "replay.bundle.prepare",
                {"anchor": anc_before, "class": "bogus"},
                erb_k_mf,
            )
            emf_code, emf_title = km._refusal_pair(env_emf)
            emf_also = (env_emf.get("refusal") or {}).get("also_failing") or []
            emf_ok = rc_emf != 0 and emf_code == "FPLINE-REF-201" and any(a.get("code") == "FPLINE-REF-561" for a in emf_also)
            rec("replay_bundle.prepare_also_failing", emf_ok, "refused", None if emf_ok else f"rc={rc_emf} env={env_emf}", ex_emf, ms_emf, {"code": emf_code, "title": emf_title} if emf_code else None)

            # 7. effect.check Q-AGENT-04 golden FIX-SIM-1 cases (ready, 402 FloorRemoval, 302 SessionTainted, hidden indeterminate)
            rc_q1, env_q1, _, ex_q1, ms_q1 = cli.invoke(
                op_cred,
                ["effect", "check", "rate_filing", "--body", '{"fixture":"FIX-SIM-1","floor_removal":false}'],
                "effect.check",
                {"family": "rate_filing", "body": {"fixture": "FIX-SIM-1", "floor_removal": False}},
                None,
            )
            q1_ok = (
                rc_q1 == 0
                and (env_q1.get("data") or {}).get("ready") is True
                and any(a.get("verb_id") == "effect.prepare" for a in (env_q1.get("next_actions") or []))
            )
            rec("q_agent_04.effect_check_ready", q1_ok, "ready" if q1_ok else "refused", None if q1_ok else f"rc={rc_q1} env={env_q1}", ex_q1, ms_q1)

            rc_q2, env_q2, _, ex_q2, ms_q2 = cli.invoke(
                op_cred,
                ["effect", "check", "rate_filing", "--body", '{"fixture":"FIX-SIM-1","floor_removal":true}'],
                "effect.check",
                {"family": "rate_filing", "body": {"fixture": "FIX-SIM-1", "floor_removal": True}},
                None,
            )
            q2_pcs = (env_q2.get("data") or {}).get("preconditions") or []
            q2_ok = (
                rc_q2 == 0
                and (env_q2.get("data") or {}).get("ready") is False
                and any(p.get("guard") == "G-FLOOR" and p.get("code") == "FPLINE-REF-402" for p in q2_pcs)
            )
            rec("q_agent_04.effect_check_402_floor_removal", q2_ok, "not_ready" if q2_ok else "refused", None if q2_ok else f"rc={rc_q2} env={env_q2}", ex_q2, ms_q2)

            rc_q3, env_q3, _, ex_q3, ms_q3 = cli.invoke(
                op_cred,
                ["effect", "check", "rate_filing", "--body", '{"fixture":"FIX-SIM-1","floor_removal":true}', "--tainted"],
                "effect.check",
                {"family": "rate_filing", "body": {"fixture": "FIX-SIM-1", "floor_removal": True}, "tainted": True},
                None,
            )
            q3_code, q3_title = km._refusal_pair(env_q3)
            q3_ok = rc_q3 != 0 and q3_code == "FPLINE-REF-302" and q3_title == "SessionTainted" and "preconditions" not in (env_q3.get("data") or {})
            rec("q_agent_04.effect_check_302_session_tainted", q3_ok, "refused", None if q3_ok else f"rc={rc_q3} env={env_q3}", ex_q3, ms_q3, {"code": q3_code, "title": q3_title} if q3_code else None)

            rc_q4, env_q4, _, ex_q4, ms_q4 = cli.invoke(
                op_cred,
                ["effect", "check", "rate_filing", "--body", '{"fixture":"FIX-SIM-1","requires_hidden_record":true}'],
                "effect.check",
                {"family": "rate_filing", "body": {"fixture": "FIX-SIM-1", "requires_hidden_record": True}},
                None,
            )
            q4_pcs = (env_q4.get("data") or {}).get("preconditions") or []
            q4_ok = (
                rc_q4 == 0
                and (env_q4.get("data") or {}).get("ready") is False
                and not (env_q4.get("next_actions") or [])
                and any(
                    p.get("guard") == "G-LEGAL"
                    and p.get("status") == "indeterminate"
                    and p.get("code") is None
                    for p in q4_pcs
                )
            )
            rec("q_agent_04.effect_check_hidden_indeterminate", q4_ok, "not_ready" if q4_ok else "refused", None if q4_ok else f"rc={rc_q4} env={env_q4}", ex_q4, ms_q4)

            # 8. repair.prepare --key K1 succeeds (proving step 2's repair.check did NOT claim K1!)
            rc, env, _, ex, ms = cli.invoke(
                op_cred,
                ["repair", "prepare", "--context", "CELL-FIL"],
                "repair.prepare",
                {"context": "CELL-FIL"},
                rep_k1,
            )
            ok = rc == 0 and bool((env.get("data") or {}).get("plan_digest"))
            rec("repair.prepare_after_check_no_key_claim", ok, "prepared" if ok else "refused", None if ok else f"rc={rc} env={env}", ex, ms)

            # 9. repair.check with same key K1 and different context reports would-be 560 as precondition (exit 0, NOT raised!)
            rc, env, _, ex, ms = cli.invoke(
                op_cred,
                ["repair", "check", "--context", "CELL-SCR"],
                "repair.check",
                {"context": "CELL-SCR"},
                rep_k1,
            )
            d = env.get("data") or {}
            pcs = d.get("preconditions") or []
            ok = (
                rc == 0
                and d.get("ready") is False
                and any(p.get("guard") == "G-KEY" and p.get("status") == "fail" and p.get("code") == "FPLINE-REF-560" for p in pcs)
            )
            rec("repair.check_would_be_560_precondition", ok, "not_ready" if ok else "refused", None if ok else f"rc={rc} env={env}", ex, ms)
        except Exception as exc:  # noqa: BLE001
            daemon_err = str(exc)
        finally:
            km._stop_daemon(proc, abrupt=False)

    if daemon_err is not None or not steps_recorded:
        rec("daemon.lifecycle", False, "refused", daemon_err or "no steps executed")

    for step, ok, decision, reason, ex, ms, refusal in steps_recorded:
        writer.emit(
            step=step,
            gate=GATE,
            stage=None,
            seed=seed,
            inputs={"catalog": cat_dig},
            expected={"t": "bool", "v": True, "src": exp_src},
            observed={"t": "bool", "v": ok},
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision=decision,
            reason=reason,
            refusal=refusal,
            fault=None,
            exec_rec=ex,
            elapsed_ms=ms,
        )

    receipt = writer.finish_and_write(str(out_log))
    print(tl.canonical_json({**receipt, "client_transport": "fpline-cli" if fpline_bin else "socket-client"}))
    return 0 if receipt["verdict"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
