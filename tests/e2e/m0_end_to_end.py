"""Real-binary BD-105 (M0 vertical slice) + BD-097 AC #6 (`xtask check-facts`) E2E driver.

Exercises compiled `fplined` + `fpline` (+ compiled `xtask` when available) end-to-end:
  1. `filing.ingest` (Form 6 Page 700 fact -> candidate cut anchor `cut_anc`).
  2. `tariff.ceiling` (1 July 2026 exact oil index ceiling: 13906 * 1.014290 -> 14105).
  3. Exercise forecast transport with ASCII bytes. Require independent verification to refuse them.
  4. `gate.register` (CI principal) for all 14 M0 blocking & product-release stages on `cut_anc`.
  5. `gate.run GATE-RB-01` -> PASS, and `gate.run GATE-RB-05` -> publishable=true.
  6. Adverse `KA-RB-01/nopr` FAIL -> `OB-M0-STOP` opens & `delivery_stopped=true` -> lead `stop`
     discharges `OB-M0-STOP` while keeping `delivery_stopped=true` -> premature `resume --lift-stop`
     refused `FPLINE-REF-206` -> newer eligible `PASS` -> lead `resume --lift-stop` clears stop.
  7. Live `xtask check-facts` over the real committed `CELL-GATE` `gtr_` records exported via
     `fpline gate show`: verifies clean `[FACT]` citations pass (`rc == 0`) and rejects uncited
     `[FACT]`, `FAIL` witness, `measured_denominators == 0`, and `invalidated == true` tampers!
"""

from __future__ import annotations

import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd105.bd097.m0_slice_fault_lib.v1")
TRUST_HEX = "5" * 64
OBS_HEX = "6" * 64


def _short_tmp_parent() -> str | None:
    return "/tmp" if os.path.isdir("/tmp") else None


def _read_cas_json(data_dir: Path, cas_root_hex: str) -> dict[str, Any]:
    raw = (data_dir / "cas" / "roots" / f"{cas_root_hex}.root").read_bytes()
    if raw[:4] != b"FPLN" or len(raw) < 16:
        raise RuntimeError(f"bad CAS root frame: {cas_root_hex}")
    body_len = struct.unpack_from("<I", raw, 8)[0]
    body = raw[12 : 12 + body_len]
    chunk_count = struct.unpack_from("<I", body, 73)[0]
    pos = 77
    chunks: list[tuple[int, bytes]] = []
    for _ in range(chunk_count):
        idx, clen = struct.unpack_from("<II", body, pos)
        dig_hex = body[pos + 8 : pos + 40].hex()
        pos += 40
        cbytes = (data_dir / "cas" / "chunks" / f"{dig_hex}.chunk").read_bytes()
        if len(cbytes) != clen:
            raise RuntimeError(f"CAS chunk length mismatch for {dig_hex}")
        chunks.append((idx, cbytes))
    chunks.sort(key=lambda item: item[0])
    payload = b"".join(c for _, c in chunks)
    try:
        obj = json.loads(payload.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise RuntimeError(f"invalid CAS JSON for {cas_root_hex}: {exc}") from exc
    if not isinstance(obj, dict):
        raise RuntimeError(f"CAS payload is not JSON object: {cas_root_hex}")
    return obj


def _run_xtask(xtask_bin: str, args: list[str], cwd: Path) -> tuple[int, dict[str, Any] | None, str, float]:
    t0 = time.monotonic()
    cp = subprocess.run(
        [xtask_bin, *args],
        cwd=str(cwd),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        timeout=30,
        check=False,
    )
    ms = round((time.monotonic() - t0) * 1000.0, 3)
    parsed: dict[str, Any] | None = None
    out = cp.stdout.strip()
    if out:
        try:
            obj = json.loads(out)
            if isinstance(obj, dict):
                parsed = obj
        except json.JSONDecodeError:
            parsed = None
    return cp.returncode, parsed, (cp.stderr or cp.stdout).strip(), ms


def _run_suite(
    repo_root: Path,
    out_log: Path,
    fplined_bin: str,
    fpline_bin: str,
    xtask_bin: str,
) -> dict[str, Any]:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    xtask_dig = tl.blake3_file(xtask_bin) if xtask_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries" / "gates.toml"))
    fix_dig = tl.blake3_bytes(b"bd105.bd097.m0_slice_fixture.v1")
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
    if xtask_dig is not None:
        start_inputs["bin:xtask"] = xtask_dig
    seed = os.environ.get("FPLINE_TEST_CAPTURE_DIR")
    if seed:
        start_inputs["source"] = "blake3:" + os.environ["FPLINE_TEST_CAPTURE_DIGEST"]

    writer = tl.TestlogWriter(
        bead="BD-105",
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests" / "e2e" / "m0_end_to_end"),
        build_profile="m0",
        start_inputs=start_inputs,
        git_label=git_label,
    )

    def step_ok(
        step_id: str,
        elapsed_ms: float,
        cond: bool,
        decision: str,
        why: str | None = None,
        exec_rec: dict[str, Any] | None = None,
        refusal: dict[str, str] | None = None,
        fault: dict[str, Any] | None = None,
    ) -> None:
        writer.emit(
            step=step_id,
            inputs={},
            expected={"t": "bool", "v": True, "src": "spec:BD-105"},
            observed={"t": "bool", "v": cond},
            cmp_op="eq",
            verdict="PASS" if cond else "FAIL",
            decision=decision,
            reason=None if cond else ((why or f"{step_id} failed")[:500]),
            refusal=refusal,
            fault=fault,
            exec_rec=exec_rec,
            elapsed_ms=elapsed_ms,
        )
        if not cond:
            raise RuntimeError(why or f"{step_id} failed")

    xtask_checked = False
    with tempfile.TemporaryDirectory(prefix="fpl_bd105_", dir=_short_tmp_parent()) as td:
        root = Path(td)
        data_dir = root / "node"
        if seed:
            shutil.copytree(seed, data_dir)
        else:
            data_dir.mkdir()
        sock = root / "fplined.sock"
        op_cred = root / "op.cred.json"
        owner_cred = root / "owner.cred.json"
        ci_cred = root / "ci.cred.json"

        # Install the isolated scenario's graph before any client connects.
        # No fixture supplies evidence about the live tracker or a real release.
        product = {"BD-240": ["BD-019", "BD-042", "BD-049", "BD-076", "BD-077",
                               "BD-078", "BD-079", "BD-080", "BD-082", "BD-083",
                               "BD-086", "BD-096", "BD-099", "BD-103", "BD-236"],
                   "BD-236": ["BD-097"], "BD-097": ["BD-017"]}
        pending = product["BD-240"].copy()
        reached = set()
        while pending:
            dep = pending.pop()
            if dep not in reached:
                reached.add(dep)
                pending.extend(product.get(dep, []))
        if len(reached) != 17 or reached.intersection({"BD-090", "BD-091", "BD-142", "BD-056"}):
            raise RuntimeError("invalid synthetic product closure")
        snapshot = root / "product.jsonl"
        snapshot.write_text("".join(json.dumps({
            "id": key, "external_ref": key, "labels": ["m0"],
            "dependencies": [{"issue_id": key, "depends_on_id": dep, "type": "blocks"}
                             for dep in product.get(key, [])],
        }) + "\n" for key in sorted(reached | {"BD-240"})), encoding="utf-8")
        snapshots = tuple((name, snapshot) for name in ("slice105", "slice105-bad", "slice105-fixed"))
        proc: subprocess.Popen[bytes] | None = None
        try:
            proc = km._start_daemon(fplined_bin, data_dir, sock, op_cred, owner_cred, ci_cred,
                                    ratebase_issues=snapshots)
            cli = km.Client(sock, fpline_bin, fpline_dig)

            # 1. Ingest Form 6 Page 700 fact -> mint cut anchor.
            ing_key = f"fpline1:{WORLD}:fil:C001060:ff_slice_p700:FY2025:g0"
            rc, ing_env, _, ex_ing, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--fact-id", "ff_slice_p700", "--company-id", "C001060",
                    "--form-kind", "Form6", "--report-year", "2025", "--schedule", "p700",
                    "--line-code", "11", "--amount-unit", "bbl",
                    "--amount-mantissa", "190000000", "--amount-scale", "0",
                ],
                "filing.ingest",
                {
                    "fact_id": "ff_slice_p700", "company_id": "C001060", "form_kind": "Form6",
                    "report_year": 2025, "schedule": "p700", "line_code": "11",
                    "amount_unit": "bbl", "amount_mantissa": "190000000", "amount_scale": 0,
                },
                ing_key,
            )
            cut_anc = str(ing_env.get("anchor", ""))
            step_ok("slice.filing_ingest", ms, rc == 0 and cut_anc.startswith("anc_"), "accepted", f"ingest failed: {ing_env}", ex_ing)

            # 2. Exact 1 July 2026 oil ceiling via RM26-6 screen (raw scalar tariff.ceiling is refused).
            rc, ceil_env, _, ex_ceil, ms = cli.invoke(
                op_cred,
                [
                    "ratebase", "screen", "run",
                    "--recipe", "rm26_6",
                    "--prev-ceiling-hundredths-cent", "13906",
                    "--ppi-prev-scaled", "1019790",
                    "--ppi-prev2-scaled", "1000000",
                ],
                "ratebase.screen",
                {
                    "recipe": "rm26_6",
                    "prev_ceiling_hundredths_cent": "13906",
                    "ppi_prev_scaled": "1019790",
                    "ppi_prev2_scaled": "1000000",
                },
                None,
            )
            step_ok(
                "slice.tariff_ceiling", ms,
                rc == 0
                and (ceil_env.get("data") or {}).get("multiplier_millionths") == 1014290
                and (ceil_env.get("data") or {}).get("ceiling_hundredths_cent") == "14105",
                "accepted", f"ceiling mismatch: {ceil_env}", ex_ceil,
            )

            # 3. Register + resolve blinded forecast.
            fc_key = f"fpline1:{WORLD}:fcst:C001060:Q-T1-SLICE:FY2025:g0"
            rc, fc_env, _, ex_fc, ms = cli.invoke(
                op_cred,
                [
                    "forecast", "register", "--question-id", "Q-T1-SLICE", "--respondent-id", "C001060",
                    "--estimand", "observable", "--target-start-unix-secs", "1798761600",
                    "--law-kind", "gaussian", "--mean", "141.05", "--std-dev", "2.50",
                ],
                "forecast.register",
                {
                    "question_id": "Q-T1-SLICE", "respondent_id": "C001060", "estimand": "observable",
                    "target_start_unix_secs": 1798761600, "law_kind": "gaussian",
                    "mean": "141.05", "std_dev": "2.50",
                },
                fc_key,
            )
            fcd = fc_env.get("data") or {}
            fc_id = str(fcd.get("registration_id", ""))
            fc_commit = str(fcd.get("commitment_digest", ""))
            step_ok("slice.forecast_register", ms,
                    rc == 0 and fc_id.startswith("fc_") and len(fc_commit) == 64
                    and fcd.get("counted_eligible") is False and fcd.get("receipt_authentication") == "not_verified",
                    "accepted", "registration must not authenticate a receipt", ex_fc)

            proof_bytes = f"RFC3161-SLICE:{fc_commit}".encode("ascii")
            proof_hex = proof_bytes.hex()
            tok_hex = tl.blake3_hex(proof_bytes)
            fres_key = f"fpline1:{WORLD}:fcst:C001060:Q-T1-SLICE-res:FY2025:g0"
            rc, fres_env, _, ex_fres, ms = cli.invoke(
                op_cred,
                [
                    "forecast", "resolve", "--registration-id", fc_id,
                    "--receipt-unix-secs", "1796000000", "--disclosure-unix-secs", "1799000000",
                    "--trust-anchor-digest", TRUST_HEX, "--proof-hex", proof_hex,
                    "--receipt-token-digest", tok_hex, "--observation-source-digest", OBS_HEX,
                    "--outcome-value", "142.10",
                ],
                "forecast.resolve",
                {
                    "registration_id": fc_id, "receipt_unix_secs": 1796000000, "disclosure_unix_secs": 1799000000,
                    "trust_anchor_digest": TRUST_HEX, "proof_hex": proof_hex,
                    "receipt_token_digest": tok_hex, "observation_source_digest": OBS_HEX,
                    "outcome_value": "142.10",
                },
                fres_key,
            )
            # Preserve the transport disposition while checking the independent scoring boundary.
            resolution = fres_env.get("data") or {}
            step_ok(
                "slice.forecast_resolve", ms,
                rc == 0 and resolution.get("disposition") == "counted"
                and resolution.get("counted_eligible") is False
                and resolution.get("receipt_authentication") == "not_verified",
                "accepted", "synthetic resolution was missing or promoted", ex_fres,
            )
            rc, verified, _, ex_verify, ms = cli.invoke(
                op_cred, ["forecast", "show", fc_id, "--verify"], "forecast.show",
                {"registration_id": fc_id, "verify": True}, None, anchor_before=fres_env.get("anchor"),
            )
            refusal = verified.get("refusal") or {}
            step_ok(
                "slice.forecast_synthetic_refused", ms,
                rc == 7 and verified.get("event") == "refusal" and refusal.get("code") == "FPLINE-REF-608"
                and not {"opening", "counted_eligible"}.intersection(verified.get("data") or {}),
                "refused", "ASCII token must fail verification with 608", ex_verify,
                {k: refusal[k] for k in ("code", "title")} if refusal else None,
            )

            # 4. Register all 14 M0 blocking + release stages via CI principal on cut_anc.
            plan_hex = tl.blake3_hex(b"bd105-data01-plan")
            stages = [
                ("GATE-DATA-02", "M0", None, "g1"),
                ("GATE-STORE-01", "k", None, "g1"),
                ("KA-RB-01", "nopr", None, "g1"),
                ("KA-RB-01", "final", None, "g2"),
                ("KA-RB-02", "M0/multiplier", None, "g1"),
                ("KA-RB-02", "M0/movement", None, "g2"),
                ("KA-RB-03", "M0", None, "g1"),
                ("KA-RB-04", "M0", None, "g1"),
                ("GATE-RB-04", "M0", None, "g1"),
                ("GATE-DATA-01", "M0/catalogue", plan_hex, "g1"),
                ("GATE-DATA-01", "M0/linkcheck.weekly", plan_hex, "g2"),
                ("GATE-SEC-01", "M0", None, "g1"),
                ("GATE-WORD-01", "M0", None, "g1"),
                ("GATE-QST-01", "M0", None, "g1"),
            ]
            t_reg = time.monotonic()
            registered_ids: dict[str, str] = {}
            source = os.environ["FPLINE_TEST_CAPTURE_DIGEST"]
            for gid, stg, pl, gs in stages:
                cli_w = [
                    "gate", "register", "--gate-id", gid, "--stage", stg, "--outcome", "PASS",
                    "--input-digest", source,
                    "--subject", "M0", "--commit", "slice105", "--anchor", cut_anc,
                ]
                wire_a: dict[str, Any] = {
                    "input_digests": [source],
                    "gate_id": gid, "stage": stg, "outcome": "PASS",
                    "subject": "M0", "commit": "slice105", "anchor": cut_anc,
                }
                if pl is not None:
                    cli_w.extend(["--catalogue-plan-digest", pl])
                    wire_a["catalogue_plan_digest"] = pl
                gkey = f"fpline1:{WORLD}:gate:{gid}:M0:NT:{gs}"
                rc, genv, _, _, _ = cli.invoke(ci_cred, cli_w, "gate.register", wire_a, gkey)
                if rc != 0:
                    raise RuntimeError(f"gate.register {gid}/{stg} failed: {genv}")
                registered_ids[f"{gid}/{stg}"] = str((genv.get("data") or {}).get("record_id", ""))
            reg_ms = round((time.monotonic() - t_reg) * 1000.0, 3)
            step_ok(
                "slice.gate_register_14_stages", reg_ms,
                len(registered_ids) == 14 and all(v.startswith("gtr_") for v in registered_ids.values()),
                "accepted", f"unexpected registered_ids: {registered_ids}",
            )

            # 5. GATE-RB-01 -> PASS and GATE-RB-05 -> publishable=true.
            rc, rb1, _, ex_rb1, ms = cli.invoke(
                op_cred,
                ["gate", "run", "GATE-RB-01", "--anchor", cut_anc, "--commit", "slice105"],
                "gate.run",
                {"gate_id": "GATE-RB-01", "anchor": cut_anc, "commit": "slice105"},
                None,
            )
            step_ok(
                "slice.gate_rb_01_pass", ms,
                rc == 0 and (rb1.get("data") or {}).get("disposition") == "PASS",
                "accepted", f"GATE-RB-01 failed: {rb1}", ex_rb1,
            )

            def check_release(step: str, commit: str, expected: str, *, measured: bool = True) -> str:
                words = ["gate", "run", "GATE-RB-05", "--release", "rel-slice-105",
                         "--anchor", cut_anc, "--commit", commit]
                args = {"gate_id": "GATE-RB-05", "release": "rel-slice-105", "anchor": cut_anc,
                        "commit": commit}
                if measured:
                    words.extend(["--closure-passed", "true", "--closure-count", str(len(reached))])
                    args.update(closure_passed=True, closure_count=len(reached))
                code, result, _, execution, elapsed = cli.invoke(op_cred, words, "gate.run", args, None)
                data = result.get("data") or {}
                qualified = {cap["id"] for cap in data.get("capabilities", []) if cap["disposition"] == "qualified"}
                permitted = expected == "PASS"
                wanted = {"oil.index_review_replay", "oil.ceiling_and_screen", "oil.keystone_volume",
                          "gas.p520_census", "reader.questions"} if permitted else set()
                step_ok(step, elapsed,
                        code == 0 and data.get("outcome") == expected and data.get("attends") is True
                        and data.get("publishable") is permitted and qualified == wanted
                        and len(data.get("capabilities", [])) == 9 and data.get("cell_gate_unchanged") is True
                        and data.get("closure_passed") is measured
                        and (len(data.get("closure_graph_digest") or "") == (64 if measured else 0))
                        and data.get("closure_count") == (len(reached) if measured else 0)
                        and len(data.get("receipt_digest", "")) == 64,
                        "accepted", f"unexpected release for {commit}: {result}", execution)
                return data["receipt_digest"]

            def check_partial(step: str, commit: str, record_id: str, adverse: bool) -> str:
                code, result, _, execution, elapsed = cli.invoke(
                    op_cred, ["gate", "run", "GATE-RB-01", "--anchor", cut_anc, "--commit", commit],
                    "gate.run", {"gate_id": "GATE-RB-01", "anchor": cut_anc, "commit": commit}, None)
                data = result.get("data") or {}
                rows = data.get("blocking_stages", [])
                selected = [(r["stage_key"], r["selected_record_id"], r["outcome"]) for r in rows if r["eligible"]]
                stop = data.get("stop_request")
                step_ok(step, elapsed,
                        code == 0 and data.get("disposition") == ("FAIL" if adverse else "NOT-RUN")
                        and data.get("acceptance_permitted") is False and data.get("cell_gate_unchanged") is True
                        and data.get("bd_107_report_attendance_met") is False and len(rows) == 9
                        and selected == [("KA-RB-01/nopr", record_id, "FAIL" if adverse else "PASS")]
                        and sum(bool(r["missing_reason"]) for r in rows) == 8
                        and ((stop or {}).get("failing_stages") == ["KA-RB-01/nopr"] if adverse else stop is None)
                        and len(data.get("verdict_digest", "")) == 64,
                        "accepted", f"unexpected composite for {commit}: {result}", execution)
                return data["verdict_digest"]

            check_release("slice.deferred_closure", "slice105", "NOT-RUN", measured=False)
            original = check_release("slice.gate_rb_05_publishable", "slice105", "PASS")

            # 6. Adverse KA-RB-01/nopr FAIL -> OB-M0-STOP -> stop -> refused premature lift (206) -> PASS -> lift.
            rc, f_env, _, ex_f, ms = cli.invoke(
                ci_cred,
                [
                    "gate", "register", "--gate-id", "KA-RB-01", "--stage", "nopr", "--outcome", "FAIL",
                    "--subject", "M0", "--commit", "slice105-bad", "--anchor", cut_anc,
                    "--input-digest", source,
                ],
                "gate.register",
                {"gate_id": "KA-RB-01", "stage": "nopr", "outcome": "FAIL", "subject": "M0", "commit": "slice105-bad", "anchor": cut_anc, "input_digests": [source]},
                f"fpline1:{WORLD}:gate:KA-RB-01:M0:NT:g3",
            )
            fd = f_env.get("data") or {}
            fail_gtr = str(fd.get("record_id", ""))
            step_ok(
                "hard_stop.adverse_fail_opens_stop", ms,
                rc == 0 and fail_gtr.startswith("gtr_") and fd.get("ob_m0_stop_open") is True and fd.get("delivery_stopped") is True,
                "accepted", f"adverse FAIL did not open OB-M0-STOP: {f_env}", ex_f,
            )
            adverse_verdict = check_partial("hard_stop.fail_with_missing", "slice105-bad", fail_gtr, True)
            adverse_receipt = check_release("hard_stop.adverse_release", "slice105-bad", "FAIL")

            rc, st_env, _, ex_st, ms = cli.invoke(
                owner_cred,
                [
                    "gate", "decision", "register", "--decision", "stop", "--cite", fail_gtr,
                    "--reason", "acknowledging adverse KA-RB-01 hard stop",
                ],
                "gate.decision.register",
                {"decision": "stop", "cite": fail_gtr, "reason": "acknowledging adverse KA-RB-01 hard stop"},
                f"fpline1:{WORLD}:dec:KA-RB-01:M0:NT:g0",
            )
            std = st_env.get("data") or {}
            step_ok(
                "hard_stop.lead_stop_discharges_obligation", ms,
                rc == 0 and std.get("ob_m0_stop_open") is False and std.get("delivery_stopped") is True,
                "accepted", f"lead stop failed: {st_env}", ex_st,
            )
            rc, replay, _, replay_exec, ms = cli.invoke(
                owner_cred,
                ["gate", "decision", "register", "--decision", "stop", "--cite", fail_gtr,
                 "--reason", "acknowledging adverse KA-RB-01 hard stop"],
                "gate.decision.register",
                {"decision": "stop", "cite": fail_gtr, "reason": "acknowledging adverse KA-RB-01 hard stop"},
                f"fpline1:{WORLD}:dec:KA-RB-01:M0:NT:g0",
            )
            step_ok("hard_stop.repeat_stop", ms, rc == 0 and (replay.get("data") or {}).get("already_prepared") is True,
                    "accepted", f"stop was not idempotent: {replay}", replay_exec)

            rc, pr_env, _, ex_pr, ms = cli.invoke(
                owner_cred,
                [
                    "gate", "decision", "register", "--decision", "resume", "--cite", fail_gtr,
                    "--reason", "premature lift attempt", "--lift-stop",
                ],
                "gate.decision.register",
                {"decision": "resume", "cite": fail_gtr, "reason": "premature lift attempt", "lift_stop": True},
                f"fpline1:{WORLD}:dec:KA-RB-01:M0:NT:g1",
            )
            step_ok(
                "hard_stop.premature_lift_refused_206", ms,
                rc == 3
                and (pr_env.get("refusal") or {}).get("code") == "FPLINE-REF-206"
                and (pr_env.get("refusal") or {}).get("title") == "Stale"
                and (pr_env.get("refusal") or {}).get("why", "").startswith("StopCannotLiftWithoutNewerPass: "),
                "caught", f"expected 206 on premature lift: rc={rc} env={pr_env}", ex_pr,
                refusal={"code": "FPLINE-REF-206", "title": "Stale"},
                fault={"class": "premature_delivery_stop_lift", "library": FAULT_LIB_DIGEST, "trial": 0, "control": "gate.decision.stop_lift_guard"},
            )

            rc, fix_env, _, ex_fix, ms = cli.invoke(
                ci_cred,
                [
                    "gate", "register", "--gate-id", "KA-RB-01", "--stage", "nopr", "--outcome", "PASS",
                    "--subject", "M0", "--commit", "slice105-fixed", "--anchor", cut_anc,
                    "--input-digest", source,
                ],
                "gate.register",
                {"gate_id": "KA-RB-01", "stage": "nopr", "outcome": "PASS", "subject": "M0", "commit": "slice105-fixed", "anchor": cut_anc, "input_digests": [source]},
                f"fpline1:{WORLD}:gate:KA-RB-01:M0:NT:g4",
            )
            step_ok("hard_stop.newer_pass_registered", ms, rc == 0, "accepted", f"fix register failed: {fix_env}", ex_fix)
            fixed_gtr = fix_env["data"]["record_id"]
            fixed_verdict = check_partial("hard_stop.fixed_child_only", "slice105-fixed", fixed_gtr, False)
            fixed_receipt = check_release("hard_stop.incomplete_release", "slice105-fixed", "NOT-RUN")

            rc, lf_env, _, ex_lf, ms = cli.invoke(
                owner_cred,
                [
                    "gate", "decision", "register", "--decision", "resume", "--cite", fail_gtr,
                    "--reason", "reproduced clean on slice105-fixed", "--lift-stop",
                ],
                "gate.decision.register",
                {"decision": "resume", "cite": fail_gtr, "reason": "reproduced clean on slice105-fixed", "lift_stop": True},
                f"fpline1:{WORLD}:dec:KA-RB-01:M0:NT:g2",
            )
            lfd = lf_env.get("data") or {}
            step_ok(
                "hard_stop.lead_lift_clears_stop", ms,
                rc == 0 and lfd.get("ob_m0_stop_open") is False and lfd.get("delivery_stopped") is False,
                "accepted", f"stop lift failed: {lf_env}", ex_lf,
            )

            def verify_projection(step: str) -> None:
                code, env, _, execution, elapsed = cli.invoke(op_cred, ["replay", "verify"], "replay.verify", {}, None)
                data = env.get("data") or {}
                step_ok(step, elapsed,
                        code == 0 and data.get("verified") is True and data.get("live_projection_matched") is True,
                        "accepted", f"replay.verify failed: {env}", execution)

            verify_projection("slice.replay_verify_clean")
            # Restart with fresh socket and credentials over the same authority.
            # The later fix must leave both earlier candidates reproducible.
            km._stop_daemon(proc)
            proc = None
            sock, op_cred, owner_cred, ci_cred = (root / ("again." + n) for n in ("sock", "op", "owner", "ci"))
            proc = km._start_daemon(fplined_bin, data_dir, sock, op_cred, owner_cred, ci_cred,
                                    ratebase_issues=snapshots)
            cli = km.Client(sock, fpline_bin, fpline_dig)
            replayed = (
                check_partial("restart.fixed", "slice105-fixed", fixed_gtr, False),
                check_release("restart.incomplete", "slice105-fixed", "NOT-RUN"),
                check_partial("restart.adverse", "slice105-bad", fail_gtr, True),
                check_release("restart.adverse_release", "slice105-bad", "FAIL"),
                check_release("restart.original", "slice105", "PASS"),
            )
            compare_start = time.monotonic_ns()
            matched = replayed == (fixed_verdict, fixed_receipt, adverse_verdict, adverse_receipt, original)
            step_ok("restart.match_all_digests", (time.monotonic_ns() - compare_start) / 1_000_000, matched,
                    "accepted", "replayed candidate digest changed")
            verify_projection("restart.replay_verify_clean")

            # Export authoritative committed CELL-GATE CAS payloads for xtask check-facts
            # (gate.show omits measured_denominators & trace_digest; CAS holds the full signed payload).
            exported_records: list[dict[str, Any]] = []
            for gid in ("GATE-DATA-02", "GATE-STORE-01", "KA-RB-01"):
                rc, gs_env, _, _, _ = cli.invoke(op_cred, ["gate", "show", gid], "gate.show", {"gate_id": gid}, None)
                if rc != 0:
                    raise RuntimeError(f"gate.show {gid} failed: {gs_env}")
                for rec in (gs_env.get("data") or {}).get("records") or []:
                    cas_root = str(rec.get("cas_root", ""))
                    if len(cas_root) != 64:
                        raise RuntimeError(f"gate.show record missing cas_root: {rec}")
                    exported_records.append(_read_cas_json(data_dir, cas_root))
        finally:
            km._stop_daemon(proc, abrupt=False)

        # 7. Live `xtask check-facts` (BD-097 AC #6) over the REAL CELL-GATE records!
        if xtask_bin:
            xtask_checked = True
            rec_path = root / "cell_gate_records.json"
            rec_path.write_text(json.dumps({"records": exported_records}), encoding="utf-8")

            good_doc = root / "delivery_good.md"
            good_doc.write_text(
                "\n".join(
                    [
                        "# M0 Vertical Slice Delivery Notes",
                        f"- [FACT] GATE-DATA-02 passed ({registered_ids['GATE-DATA-02/M0']}).",
                        f"- [FACT] GATE-STORE-01 passed ({registered_ids['GATE-STORE-01/k']}).",
                        f"- [FACT] KA-RB-01 final passed ({registered_ids['KA-RB-01/final']}).",
                    ]
                )
                + "\n",
                encoding="utf-8",
            )
            rc, rep, err, ms = _run_xtask(
                xtask_bin, ["check-facts", "--doc", str(good_doc), "--records", str(rec_path), "--json"], repo_root
            )
            step_ok(
                "check_facts.live_gtr_citations_pass", ms,
                rc == 0 and isinstance(rep, dict) and rep.get("ok") is True and rep.get("fact_lines_checked") == 3 and rep.get("violation_count") == 0,
                "accepted", f"xtask check-facts good doc failed: rc={rc} rep={rep} err={err}",
            )

            uncited_doc = root / "delivery_uncited.md"
            uncited_doc.write_text("- [FACT] Claim without any gtr citation.\n", encoding="utf-8")
            rc, rep, err, ms = _run_xtask(
                xtask_bin, ["check-facts", "--doc", str(uncited_doc), "--records", str(rec_path), "--json"], repo_root
            )
            viols = (rep or {}).get("violations") or []
            step_ok(
                "check_facts.fault_uncited_rejected", ms,
                rc == 1 and isinstance(rep, dict) and rep.get("ok") is False and any(v.get("code") == "missing_gtr_citation" for v in viols),
                "caught", f"uncited [FACT] not caught: rc={rc} rep={rep} err={err}",
                fault={"class": "check_facts_uncited", "library": FAULT_LIB_DIGEST, "trial": 1, "control": "xtask.check_facts"},
            )

            fail_doc = root / "delivery_fail_gtr.md"
            fail_doc.write_text(f"- [FACT] Adverse witness cited as fact ({fail_gtr}).\n", encoding="utf-8")
            rc, rep, err, ms = _run_xtask(
                xtask_bin, ["check-facts", "--doc", str(fail_doc), "--records", str(rec_path), "--json"], repo_root
            )
            step_ok(
                "check_facts.fault_failing_gtr_rejected", ms,
                rc == 1 and isinstance(rep, dict) and rep.get("ok") is False and int(rep.get("violation_count", 0)) >= 1,
                "caught", f"FAIL gtr not caught: rc={rc} rep={rep} err={err}",
                fault={"class": "check_facts_fail_outcome", "library": FAULT_LIB_DIGEST, "trial": 2, "control": "xtask.check_facts"},
            )

            # Mutated zero-denominator and invalidated copies of a real record -> both caught!
            tampered_recs = [dict(r) for r in exported_records]
            zero_den_id = registered_ids["GATE-DATA-02/M0"]
            inv_id = registered_ids["GATE-STORE-01/k"]
            for r in tampered_recs:
                if r.get("record_id") == zero_den_id:
                    r["measured_denominators"] = 0
                if r.get("record_id") == inv_id:
                    r["invalidated"] = True
            tampered_path = root / "tampered_records.json"
            tampered_path.write_text(json.dumps({"records": tampered_recs}), encoding="utf-8")
            rc, rep, err, ms = _run_xtask(
                xtask_bin, ["check-facts", "--doc", str(good_doc), "--records", str(tampered_path), "--json"], repo_root
            )
            step_ok(
                "check_facts.fault_zero_denom_and_invalidated_rejected", ms,
                rc == 1 and isinstance(rep, dict) and rep.get("ok") is False and int(rep.get("violation_count", 0)) >= 2,
                "caught", f"zero_denom/invalidated tampers not caught: rc={rc} rep={rep} err={err}",
                fault={"class": "check_facts_zero_denom_invalidated", "library": FAULT_LIB_DIGEST, "trial": 3, "control": "xtask.check_facts"},
            )

    rcpt = writer.finish_and_write(str(out_log))
    return {
        "bead": "BD-105",
        "covers": ["BD-105", "BD-097"],
        "client_transport": "fpline-cli" if fpline_bin else "raw-unix-socket",
        "xtask_check_facts": "live-xtask" if xtask_checked else "skipped-no-xtask-bin",
        "log_digest": rcpt["log_digest"],
        "trace_digest": rcpt["trace_digest"],
        "verdict": rcpt["verdict"],
    }


def main() -> int:
    if len(sys.argv) != 6:
        sys.stderr.write("usage: m0_end_to_end.py <repo_root> <out_log> <fplined_bin> <fpline_bin_or_empty> <xtask_bin_or_empty>\n")
        return 2
    try:
        summary = _run_suite(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5])
    except Exception as exc:
        sys.stderr.write(f"m0_end_to_end: {exc}\n")
        return 1
    sys.stdout.write(json.dumps(summary, sort_keys=True, separators=(",", ":")) + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
