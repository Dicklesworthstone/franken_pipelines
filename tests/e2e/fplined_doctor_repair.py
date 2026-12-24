"""Real-binary BD-046 doctor, repair, isolation, pagination, and F1 E2E driver."""

from __future__ import annotations

import json
import os
import platform
import select
import shlex
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
BASE_DOCTOR_IDS = [
    "CHK-DEPLOYMENT-SUPPORT",
    "CHK-DURABILITY-01",
    "CHK-LEDGER-F2",
    "CHK-OBLIGATION-QUIESCENCE",
    "CHK-PROFILE-01",
    "CHK-PROJECTION-01",
    "CHK-ROLE-ISOLATION",
    "CHK-SUPERVISOR-01",
]
REPAIR_FAULTS = {
    "fault.tear_tail": ("torn_tail", "f2a_quarantine"),
    "fault.corrupt_committed": ("corrupt_range_b", "publication_stop"),
}
SPEC_TITLES = {
    "FPLINE-REF-201": "NoClaimInDomain",
    "FPLINE-REF-221": "VintageUnspecified",
    "FPLINE-REF-305": "WorldMismatch",
    "FPLINE-REF-306": "RoleNotHeld",
    "FPLINE-REF-309": "MintSurface",
    "FPLINE-REF-542": "WriterDegraded",
    "FPLINE-REF-561": "StaleAnchor",
}


def _public_exec(record: dict[str, Any] | None) -> dict[str, Any] | None:
    if record is None:
        return None
    argv = record["argv"]
    return {**record, "argv": [
        "<redacted>" if i and argv[i - 1] in ("--key", "--idempotency-key", "--token", "--cursor") else word
        for i, word in enumerate(argv)
    ]}


def _terminal(raw: bytes, env: dict[str, Any], verb: str, event: str) -> bool:
    flags = env.get("flags")
    return (
        raw.endswith(b"\n") and raw.count(b"\n") == 1 and b"\r" not in raw
        and env.get("v") == 1 and env.get("verb") == verb and env.get("event") == event
        and isinstance(flags, dict) and set(flags) == {
            "execution_authorized", "integrity_signoff", "maop_of_record_claim",
            "regulatory_compliance_claim", "custody_transfer_certified", "filing_claim",
            "return_to_service", "tariff_effectiveness_claim", "hca_designation", "no_leak_claim",
        } and all(v is False for v in flags.values())
    )


def _candidate_backend(data_dir: Path) -> dict[str, Any]:
    """Reconstruct the pinned runtime wire bytes independently of doctor."""
    system = "macos" if sys.platform == "darwin" else sys.platform
    machine = platform.machine().lower()
    arch = {"arm64": "aarch64", "amd64": "x86_64"}.get(machine, machine)
    flush = "darwin_f_fullfsync_and_dir_sync" if system == "macos" else "posix_fsync_file_and_dir"
    canonical = (f"schema=1\nos={system}\narch={arch}\nfilesystem=local-posix-fs\n"
                 f"flush_mode={flush}\nsupport_status=candidate_only_unsupported\n")
    return {
        "os": system, "arch": arch, "filesystem_label": "local-posix-fs", "flush_mode": flush,
        "support_status": "candidate_only_unsupported", "digest": tl.blake3_hex(canonical.encode()),
        "device": (data_dir / "ledger").stat().st_dev, "reference_host": None,
        "deployment_support": "unsupported", "support_reason": "m0_rehearsal_cannot_close_m1_gate",
    }


def _short_tmp_parent() -> str | None:
    cur = os.environ.get("TMPDIR", "/tmp")
    return "/tmp" if len(cur) > 70 else None


def _queued_read_survives_trickle(sock_path: Path, cred: dict[str, Any], cut: str | None) -> bool:
    """The second peer must get the retained cut while the first withholds LF."""
    frame = json.dumps({
        "credential_id": cred["credential_id"], "token": cred["token"],
        "verb": "anchor.show", "args": {},
    }, separators=(",", ":")).encode("utf-8")
    with socket.socket(socket.AF_UNIX) as slow, socket.socket(socket.AF_UNIX) as queued:
        slow.settimeout(2)
        queued.settimeout(2)
        slow.connect(str(sock_path))
        slow.sendall(frame)
        queued.sendall(frame + b"\n")
        # Feed bytes much more frequently than the five-second I/O budget.
        # A per-syscall timer never expires here. Bound the negative case too.
        end = time.monotonic() + 9
        fragments = 0
        while time.monotonic() < end:
            try:
                if select.select([slow], [], [], 0.25)[0]:
                    if slow.recv(1):
                        return False
                    break
                slow.sendall(b" ")
                fragments += 1
            except (BrokenPipeError, ConnectionResetError):
                break
        else:
            return False
        with queued.makefile("rb") as reply:
            line = reply.readline(65537)
        if fragments < 2 or not line.endswith(b"\n"):
            return False
        try:
            result = json.loads(line)
        except ValueError:
            return False
        envelope = result.get("envelope") if isinstance(result, dict) else None
        return (isinstance(envelope, dict) and result.get("exit") == 0
                and envelope.get("event") == "result" and envelope.get("verb") == "anchor.show"
                and bool(cut) and envelope.get("anchor") == cut)


def _registered_faults() -> tuple[dict[str, Any] | None, dict[str, str]]:
    """The Cargo test supplies BD-043's CAS-backed V-10 registration."""
    manifest = os.environ.get("FPLINE_BD046_FAULTS")
    cas_root = os.environ.get("FPLINE_BD046_CAS")
    if manifest is None and cas_root is None:
        # A standalone run can still exercise the ordinary service contract.
        # It cannot claim the registered fault trials.
        return None, {}
    if not manifest or not cas_root or not tl.BLAKE3_RE.fullmatch("blake3:" + cas_root):
        raise ValueError("incomplete BD-046 registration")
    try:
        library = json.loads(manifest)
    except ValueError as exc:
        raise ValueError("malformed BD-046 fault library") from exc
    if (not isinstance(library, dict) or library.get("schema") != "fpline.fault_library_v10/1"
            or library.get("library_name") != "bd046-service-ledger-v1"
            or not isinstance(library.get("classes"), dict)
            or set(library["classes"]) != {pair[0] for pair in REPAIR_FAULTS.values()}):
        raise ValueError("wrong BD-046 fault library")
    digest = library.get("library_digest")
    if not isinstance(digest, str) or not tl.BLAKE3_RE.fullmatch(digest):
        raise ValueError("wrong BD-046 library digest")
    for name, control in REPAIR_FAULTS.values():
        entry = library["classes"][name]
        if (not isinstance(entry, dict) or entry.get("owner_bead") != "BD-046"
                or entry.get("kind") != "deterministic" or entry.get("trials") != 1
                or entry.get("controls") != [control]):
            raise ValueError("wrong BD-046 class registration")
        tl.validate_fault_against_library(
            {"class": name, "control": control, "trial": 0, "library": digest}, library, digest, 0,
        )
    return library, {"mutation_library": digest, "mutation_cas": "blake3:" + cas_root,
                     "repair_fixture": tl.blake3_file(__file__)}


def _ingest_fact(
    cli: km.Client,
    cred: Path,
    fact_id: str,
    mantissa: str,
    anchor_before: str | None = None,
    *,
    generation: int = 0,
) -> tuple[int, dict[str, Any], bytes, dict[str, Any] | None, float]:
    key = f"fpline1:{WORLD}:ingest:C000118:{fact_id}:FY2025:g{generation}"
    argv = [
        "filing",
        "ingest",
        "--fact-id",
        fact_id,
        "--company-id",
        "C000118",
        "--form-kind",
        "form6",
        "--report-year",
        "2025",
        "--schedule",
        "page700",
        "--line-code",
        "line9",
        "--account",
        "400",
        "--amount-mantissa",
        mantissa,
        "--amount-scale",
        "2",
        "--amount-unit",
        "USD",
    ]
    args = {
        "fact_id": fact_id,
        "company_id": "C000118",
        "form_kind": "form6",
        "report_year": 2025,
        "schedule": "page700",
        "line_code": "line9",
        "account": "400",
        "amount_mantissa": mantissa,
        "amount_scale": 2,
        "amount_unit": "USD",
    }
    return cli.invoke(cred, argv, "filing.ingest", args, key, anchor_before=anchor_before)


def run_suite(repo_root: str, fplined_bin: str, fpline_bin: str, out_log: str) -> int:
    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    verbs_dig = tl.blake3_file(str(Path(repo_root) / "registries/verbs.toml"))
    lock_dig = tl.blake3_file(str(Path(repo_root) / "franken-stack.lock"))
    git_label, commit_dig = tl.commit_digest(repo_root, [fplined_dig, verbs_dig, lock_dig])
    expect_m0 = os.environ.get("FPLINE_EXPECT_M0", "0") == "1"
    expected_doctor_ids = sorted(BASE_DOCTOR_IDS + (["CHK-AUTHZ-CATALOG"] if expect_m0 else []))
    doctor_fixture_bytes = json.dumps(expected_doctor_ids, separators=(",", ":")).encode("utf-8")
    fixtures_dig = tl.blake3_bytes(doctor_fixture_bytes)
    try:
        library, fault_pins = _registered_faults()
    except (ValueError, AssertionError) as exc:
        raise RuntimeError("invalid BD-043 repair registration") from exc

    start_inputs: dict[str, str] = {
        "bin:fplined": fplined_dig,
        "commit": commit_dig,
        "fixtures": fixtures_dig,
        **fault_pins,
        "registry": verbs_dig,
        "stack_lock": lock_dig,
    }
    if fpline_dig is not None:
        start_inputs["bin:fpline"] = fpline_dig

    writer = tl.TestlogWriter(
        bead="BD-046",
        repo_root=repo_root,
        script_path=str(Path(repo_root) / "tests/e2e/fplined_doctor_repair"),
        build_profile="debug",
        start_inputs=start_inputs,
        git_label=git_label,
    )

    def emit_bool(
        step: str,
        cond: bool,
        decision: str,
        elapsed_ms: float,
        *,
        inputs: dict[str, str] | None = None,
        exec_rec: dict[str, Any] | None = None,
        refusal: dict[str, str] | None = None,
        reason: str | None = None,
        src: str = "spec:BD-046",
    ) -> None:
        fault = None
        if step in REPAIR_FAULTS:
            name, control = REPAIR_FAULTS[step]
            fault = {"class": name, "library": fault_pins["mutation_library"],
                     "trial": 0, "control": control if cond else "missed"}
            decision = "caught" if cond else "missed"
        writer.emit(
            step=step,
            inputs=inputs or {},
            expected={"t": "bool", "v": True, "src": src},
            observed={"t": "bool", "v": cond},
            cmp_op="eq",
            verdict="PASS" if cond else "FAIL",
            decision=decision,
            reason=None if cond else (reason or f"{step} assertion failed"),
            refusal=refusal,
            fault=fault,
            exec_rec=_public_exec(exec_rec),
            elapsed_ms=elapsed_ms,
        )

    def check_refusal(
        step: str,
        rc: int,
        env_obj: dict[str, Any],
        exec_rec: dict[str, Any] | None,
        elapsed_ms: float,
        exp_exit: int,
        exp_codes: set[str],
        exp_case: str = "",
    ) -> None:
        code, title = km._refusal_pair(env_obj)
        ref = {"code": code, "title": title} if tl.REFUSAL_CODE_RE.fullmatch(code) and title else None
        primary_code = code if code in exp_codes else sorted(exp_codes)[0]
        primary_title = SPEC_TITLES[primary_code]
        why = str((env_obj.get("refusal") or {}).get("why", ""))
        ok = (rc == exp_exit and code in exp_codes and title == primary_title
              and why.startswith(exp_case + ": " if exp_case else ""))
        observed = {"t": "refusal", **ref} if ref else {"t": "str", "v": f"exit={rc}"}
        writer.emit(
            step=step,
            inputs={},
            expected={"t": "refusal", "code": primary_code, "title": primary_title, "src": "spec:BD-046"},
            observed=observed,
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="refused",
            reason=None if ok else f"rc={rc} (want {exp_exit}), code={code!r} (want {sorted(exp_codes)}), title={title!r} (want {primary_title!r}), why={why!r} (want {exp_case!r} first)",
            refusal=ref,
            fault=None,
            exec_rec=_public_exec(exec_rec),
            elapsed_ms=elapsed_ms,
        )

    with tempfile.TemporaryDirectory(prefix="fpl_bd046_", dir=_short_tmp_parent()) as td:
        tmp = Path(td)
        data_dir = tmp / "data"
        data_dir.mkdir(mode=0o700)
        sock_path = tmp / "f.sock"
        op_cred = tmp / "op.cred.json"
        owner_cred = tmp / "owner.cred.json"
        ci_cred = tmp / "ci.cred.json"
        spoof_cred = tmp / "spoof.cred.json"
        proc: subprocess.Popen[bytes] | None = None
        started = False

        try:
            t0 = time.monotonic_ns()
            proc = km._start_daemon(fplined_bin, data_dir, sock_path, op_cred, owner_cred, ci_cred)
            started = True
            start_ms = (time.monotonic_ns() - t0) / 1_000_000.0
            emit_bool("daemon.start_daemon", proc.poll() is None and sock_path.exists(), "accepted", start_ms)

            cli = km.Client(sock_path, fpline_bin, fpline_dig)

            # 1. Cross-role refusal: owner principal lacks Harvester capability to stage a harvest plan.
            anc = cli.current_anchor(owner_cred)
            h_key = f"fpline1:{WORLD}:harvest:ferc:plan1:NT:g0"
            rc, env, _, ex, ms = cli.invoke(
                owner_cred,
                ["survey", "source", "harvest", "--stage", "--source-key", "ferc", "--endpoint", "http://127.0.0.1:1/x"],
                "survey.source.harvest",
                {"stage_plan": True, "source_key": "ferc", "endpoint": "http://127.0.0.1:1/x"},
                h_key,
                anchor_before=anc,
            )
            check_refusal("daemon.cross_role", rc, env, ex, ms, exp_exit=7, exp_codes={"FPLINE-REF-306"})

            # 2. Same-UID credential spoof: owner's credential_id paired with operator's token on same UID.
            op_obj = json.loads(op_cred.read_text(encoding="utf-8"))
            owner_obj = json.loads(owner_cred.read_text(encoding="utf-8"))
            started_ns = time.monotonic_ns()
            responsive = _queued_read_survives_trickle(sock_path, op_obj, anc)
            emit_bool("daemon.peer_deadline", responsive, "measured",
                      (time.monotonic_ns() - started_ns) / 1_000_000.0)
            spoof_obj = dict(owner_obj)
            spoof_obj["token"] = op_obj["token"]
            spoof_cred.write_text(json.dumps(spoof_obj), encoding="utf-8")
            os.chmod(spoof_cred, 0o600)
            rc, env, _, ex, ms = cli.invoke(spoof_cred, ["doctor", "run"], "doctor.run", {}, None, anchor_before=anc)
            check_refusal("daemon.same_uid_spoof", rc, env, ex, ms, exp_exit=7, exp_codes={"FPLINE-REF-305"})

            # 3. Same-UID distinct principals observe distinct identities and zero token leakage.
            rc1, e_p1, raw1, ex1, ms1 = cli.invoke(op_cred, ["principal", "show"], "principal.show", {}, None, anchor_before=anc)
            rc2, e_p2, raw2, _, ms2 = cli.invoke(owner_cred, ["principal", "show"], "principal.show", {}, None, anchor_before=anc)
            p1_id = (e_p1.get("data") or {}).get("principal_id")
            p2_id = (e_p2.get("data") or {}).get("principal_id")
            leaked = (
                op_obj["token"].encode("utf-8") in raw1 + raw2
                or owner_obj["token"].encode("utf-8") in raw1 + raw2
            )
            emit_bool(
                "daemon.same_uid_distinct_principals",
                rc1 == 0 and rc2 == 0 and bool(p1_id) and bool(p2_id) and p1_id != p2_id and not leaked,
                "measured",
                ms1 + ms2,
                exec_rec=ex1,
                reason=f"rc=({rc1},{rc2}) principals=({p1_id!r},{p2_id!r}) leaked={leaked}",
            )

            # 4. Doctor check list matches pinned §44.6 contract (CHK-DURABILITY-01 is candidate-only `warn`).
            rc, env_doc, _, ex, ms = cli.invoke(op_cred, ["doctor", "run"], "doctor.run", {}, None, anchor_before=anc)
            checks = (env_doc.get("data") or {}).get("checks")
            schema_ok = isinstance(checks, list) and all(
                isinstance(c, dict)
                and set(c.keys()) == {"id", "status", "evidence", "fix"}
                and all(isinstance(c[k], str) for k in ("id", "status", "evidence", "fix"))
                for c in checks
            )
            obs_ids = sorted(c["id"] for c in checks) if schema_ok else []
            expected_status = {"CHK-DURABILITY-01": "warn", "CHK-DEPLOYMENT-SUPPORT": "fail"}
            statuses_ok = schema_ok and all(c["status"] == expected_status.get(c["id"], "pass") for c in checks)
            expected_backend = _candidate_backend(data_dir)
            observed_backend = (env_doc.get("data") or {}).get("backend_manifest")
            support = next((c["evidence"] for c in checks if c["id"] == "CHK-DEPLOYMENT-SUPPORT"), "") if schema_ok else ""
            backend_ok = (
                observed_backend == expected_backend
                and "support=unsupported" in support
                and "reason=" + expected_backend["support_reason"] in support
                and "manifest=" + expected_backend["digest"] in support
            )
            doc_ok = rc == 0 and schema_ok and obs_ids == expected_doctor_ids and statuses_ok and backend_ok
            writer.emit(
                step="daemon.doctor",
                inputs={"fixtures": fixtures_dig, "backend_manifest": "blake3:" + expected_backend["digest"]},
                expected={"t": "list", "v": [{"t": "str", "v": i} for i in expected_doctor_ids], "src": f"fixture:{fixtures_dig}"},
                observed={"t": "list", "v": [{"t": "str", "v": i} for i in obs_ids]},
                cmp_op="set_eq",
                verdict="PASS" if doc_ok else "FAIL",
                decision="measured",
                reason=None if doc_ok else f"rc={rc} schema_ok={schema_ok} statuses_ok={statuses_ok} backend_ok={backend_ok} ids={obs_ids}",
                refusal=None,
                fault=None,
                exec_rec=ex,
                elapsed_ms=ms,
            )

            # 5. Seed two CELL-FIL batches, open page 1 (limit=1), concurrently append batch 3, confirm page 2 stays cut-pinned.
            rc_f1, _, _, _, ms_f1 = _ingest_fact(cli, op_cred, "ff_bd046_01", "100", anc)
            rc_f2, e_f2, _, ex_f2, ms_f2 = _ingest_fact(cli, op_cred, "ff_bd046_02", "200")
            seed_anc = e_f2.get("anchor")
            emit_bool("daemon.seed_filings", rc_f1 == 0 and rc_f2 == 0 and bool(seed_anc), "accepted", ms_f1 + ms_f2, exec_rec=ex_f2)

            rc_pg1, e_pg1, _, ex_pg1, ms_pg1 = cli.invoke(
                op_cred,
                ["log", "show", "--context", "CELL-FIL", "--limit", "1"],
                "log.show",
                {"context": "CELL-FIL", "limit": 1},
                None,
                anchor_before=seed_anc,
            )
            d_pg1 = e_pg1.get("data") or {}
            cursor = d_pg1.get("next_cursor")
            pin1 = d_pg1.get("pinned_max_seq")
            emit_bool(
                "daemon.page1",
                rc_pg1 == 0 and isinstance(cursor, str) and cursor.startswith("cur_fpline-page1.")
                and pin1 == 2 and e_pg1.get("anchor") == seed_anc,
                "measured",
                ms_pg1,
                exec_rec=ex_pg1,
                reason=f"rc={rc_pg1} page token present={bool(cursor)} pin1={pin1!r}",
            )

            rc_f3, e_f3, _, ex_f3, ms_f3 = _ingest_fact(cli, op_cred, "ff_bd046_03", "300", seed_anc)
            post_append_anc = e_f3.get("anchor")
            emit_bool(
                "daemon.append",
                rc_f3 == 0 and bool(post_append_anc) and post_append_anc != seed_anc,
                "accepted",
                ms_f3,
                exec_rec=ex_f3,
            )

            # Cross-principal cursor reuse on the same UID must refuse with 305 WorldMismatch.
            rc_cp, e_cp, _, ex_cp, ms_cp = cli.invoke(
                owner_cred,
                ["log", "show", "--cursor", str(cursor or "cur_missing"), "--limit", "1"],
                "log.show",
                {"cursor": str(cursor or "cur_missing"), "limit": 1},
                None,
                anchor_before=post_append_anc,
            )
            check_refusal("daemon.page_other_principal", rc_cp, e_cp, ex_cp, ms_cp, exp_exit=7, exp_codes={"FPLINE-REF-305"})
            actions = e_cp.get("next_actions") or []
            emit_bool("daemon.page_restart", (
                len(actions) == 1 and actions == (e_cp.get("refusal") or {}).get("fix")
                and actions[0].get("verb_id") == "log.show" and actions[0].get("args") == {}
                and actions[0].get("anchor") == post_append_anc and "cursor" not in actions[0]
                and str(cursor) not in json.dumps(e_cp)
            ), "measured", ms_cp)

            # Page 2 for the original principal remains pinned to seq 2 (does not emit seq 3).
            rc_pg2, e_pg2, _, ex_pg2, ms_pg2 = cli.invoke(
                op_cred,
                ["log", "show", "--cursor", str(cursor or "cur_missing"), "--limit", "10"],
                "log.show",
                {"cursor": str(cursor or "cur_missing"), "limit": 10},
                None,
                anchor_before=post_append_anc,
            )
            d_pg2 = e_pg2.get("data") or {}
            seqs2 = [b.get("seq") for b in (d_pg2.get("batches") or [])]
            emit_bool(
                "daemon.page2",
                rc_pg2 == 0 and e_pg2.get("anchor") == seed_anc and d_pg2.get("pinned_max_seq") == pin1
                and seqs2 == [2] and d_pg2.get("next_cursor") is None,
                "measured",
                ms_pg2,
                exec_rec=ex_pg2,
                reason=f"rc={rc_pg2} pin2={d_pg2.get('pinned_max_seq')!r} seqs2={seqs2!r}",
            )

            # The nested log must read the previous publication even after
            # the third ingest. Inspect the record boundary without submitting it.
            rc, question, raw, ex, ms = cli.invoke(
                op_cred, ["question", "run", "Q-RATES-07", "--as-of", str(seed_anc), "--year", "2024"],
                "question.run", {"question_id": "Q-RATES-07", "as_of": seed_anc, "year": 2024},
                None, anchor_before=post_append_anc,
            )
            answer = question.get("data") or {}
            steps = answer.get("steps") or []
            log = steps[0].get("envelope") or {} if len(steps) == 1 else {}
            stop = answer.get("next_action") or {}
            actions = question.get("next_actions") or []
            bound = (
                len(actions) == 1 and actions[0].get("verb_id") == "ratebase.screen.register"
                and actions[0].get("disposition") == "caller_submit" and actions[0].get("anchor") == seed_anc
                and actions[0].get("args") == stop.get("args")
                and (actions[0].get("key_spec") or {}).get("tcoord") == "FY2024"
            ) if expect_m0 else not actions and stop.get("disposition") == "await_outcome"
            emit_bool("daemon.question_cut", (
                rc == 0 and _terminal(raw, question, "question.run", "result")
                and question.get("anchor") == answer.get("pinned_anchor") == seed_anc != post_append_anc
                and log.get("verb") == "log.show" and log.get("anchor") == seed_anc
                and (log.get("data") or {}).get("context") == "CELL-SCR"
                and stop.get("verb") == "ratebase.screen.register" and stop.get("step_index") == 1
                and (stop.get("args") or {}).get("year") == 2024 and bound
                and answer.get("authority_unchanged") is True and cli.current_anchor(op_cred) == post_append_anc
            ), "measured", ms, exec_rec=ex, src="spec:BD-048")

            if fpline_bin:
                # BD-045. A second revision makes a bare read ambiguous. Compare
                # human and machine stdout byte for byte before advancing again.
                fact = "ff_bd046_01"
                rc, rev, _, ex, ms = _ingest_fact(cli, op_cred, fact, "400", post_append_anc, generation=1)
                pinned = rev.get("anchor")
                emit_bool("daemon.fix_revision", rc == 0 and bool(pinned) and pinned != post_append_anc,
                          "accepted", ms, exec_rec=ex)
                read = ["filing", "get", "--fact-id", fact]
                rc, refusal, raw, ex, ms = cli.invoke(
                    op_cred, read, "filing.get", {"fact_id": fact}, None, anchor_before=pinned,
                )
                check_refusal("daemon.fix_refusal", rc, refusal, ex, ms, exp_exit=3, exp_codes={"FPLINE-REF-221"})
                stderr = bytearray()
                human_rc, _, human_raw, human_ex, human_ms = cli.invoke(
                    op_cred, read, "filing.get", {"fact_id": fact}, None,
                    extra_cli=["--human"], anchor_before=pinned, stderr_out=stderr,
                )
                lines = stderr.decode("utf-8").splitlines()
                commands = [line for line in lines if line.startswith("fpline ")]
                words = shlex.split(commands[0]) if len(commands) == 1 else []
                expected = ["fpline", "filing", "get", "--as-of", pinned, "--fact-id", fact, "--vintage", "latest-at-cut"]
                valid = (
                    human_rc == rc == 3 and human_raw == raw and _terminal(raw, refusal, "filing.get", "refusal")
                    and refusal.get("anchor") == pinned and words == expected
                    and lines.count("Fix") == 1 and lines[lines.index("Fix") + 1:][:1] == commands
                    and op_obj["token"].encode() not in stderr and str(op_cred).encode() not in stderr
                )
                emit_bool("daemon.fix_human", valid, "measured", human_ms, exec_rec=human_ex)
                if not valid:
                    raise RuntimeError("refusal did not provide exactly the safe cut-pinned read")
                rc, later, _, ex, ms = _ingest_fact(cli, op_cred, fact, "500", pinned, generation=2)
                post_append_anc = later.get("anchor")
                emit_bool("daemon.fix_advance", rc == 0 and bool(post_append_anc) and post_append_anc != pinned,
                          "accepted", ms, exec_rec=ex)
                # Only the verified argv goes to the pinned binary, never a shell.
                rc, retried, raw, ex, ms = cli.invoke(
                    op_cred, words[1:], "filing.get", {"fact_id": fact, "as_of": pinned, "vintage": "latest-at-cut"},
                    None, anchor_before=post_append_anc,
                )
                data = retried.get("data") or {}
                emit_bool("daemon.fix_retry", (
                    rc == 0 and _terminal(raw, retried, "filing.get", "result") and retried.get("anchor") == pinned
                    and data.get("fact_id") == fact and data.get("amount_mantissa") == "400"
                    and data.get("vintage") == 4 and data.get("served_from") == "ledger_cut"
                ), "measured", ms, exec_rec=ex)

            # 6. Only the Cargo wrapper can supply the registered BD-043 trials.
            # The daemon created this ledger in the private test directory.
            if library is not None:
                segment = data_dir / "ledger" / "CELL-FIL" / "gen-000001.seg"
                original = segment.read_bytes()
                verify = ["log", "verify", "--context", "CELL-FIL"]
                context = {"context": "CELL-FIL"}
                rc, healthy, _, _, _ = cli.invoke(
                    op_cred, verify, "log.verify", context, None, anchor_before=post_append_anc,
                )
                prefix = (healthy.get("data") or {}).get("verified_seq")
                if (rc != 0 or not original or not isinstance(prefix, int) or prefix < 3
                        or healthy["data"].get("damage_class") != "healthy"):
                    raise RuntimeError("fault fixture requires a verified ledger prefix")
                backend_pin = "blake3:" + expected_backend["digest"]

                def run_verify():
                    return cli.invoke(
                        op_cred, [*verify, "--quarantine-torn-tail"], "log.verify",
                        {**context, "quarantine_torn_tail": True}, None, anchor_before=post_append_anc,
                    )

                def diagnostic_refusal(reply: dict[str, Any]) -> dict[str, str] | None:
                    code, title = km._refusal_pair(reply)
                    return {"code": code, "title": title} if tl.REFUSAL_CODE_RE.fullmatch(code) and title else None

                # Three bytes of a little-endian frame length cannot complete
                # a record. Retain those exact bytes on both diagnosis attempts.
                tail = b"\x01\x00\x00"
                with segment.open("ab") as test_segment:
                    test_segment.write(tail)
                torn = original + tail
                saved = data_dir / "quarantine" / f"torn-cell-fil-{len(original)}-{tl.blake3_hex(tail)}.bin"
                first_rc, first, _, first_ex, first_ms = run_verify()
                saved_once = saved.is_file() and saved.read_bytes() == tail
                repeat_rc, repeat, _, _, repeat_ms = run_verify()
                caught = saved_once and saved.read_bytes() == tail and segment.read_bytes() == torn
                for status, response in [(first_rc, first), (repeat_rc, repeat)]:
                    evidence = response.get("data") or {}
                    caught = caught and (
                        status == 0 and evidence.get("damage_class") == "F2(a):torn_tail"
                        and evidence.get("verified_prefix_seq") == prefix
                        and evidence.get("torn_offset") == len(original)
                        and evidence.get("torn_tail_bytes") == len(tail)
                        and evidence.get("quarantined_file") == saved.name
                    )
                emit_bool("fault.tear_tail", caught, "caught", first_ms + repeat_ms, exec_rec=first_ex,
                          refusal=diagnostic_refusal(first),
                          inputs={"backend_manifest": backend_pin, "source_segment": tl.blake3_bytes(original),
                                  "damaged_segment": tl.blake3_file(str(segment)), "tail": tl.blake3_bytes(tail)})
                if not caught:
                    raise RuntimeError("torn tail was not preserved")

                # Completing the length and adding a full invalid frame after
                # the published footer makes this F2(b), not a proven tear.
                # Leave the acknowledged batches intact for reviewed recovery.
                suffix = b"\x00\xff"
                with segment.open("ab") as test_segment:
                    test_segment.write(suffix)
                damaged = torn + suffix
                bad_rc, corrupt, _, bad_ex, bad_ms = run_verify()
                diagnosis = corrupt.get("data") or {}
                batches = d_pg1.get("batches")
                if not isinstance(batches, list) or len(batches) != 1 or not isinstance(batches[0], dict):
                    raise RuntimeError("expected a retained batch from page one")
                batch_id = batches[0].get("batch_id")
                if not isinstance(batch_id, str) or not batch_id:
                    raise RuntimeError("missing retained batch identifier")
                stop_rc, stopped, _, stop_ex, stop_ms = cli.invoke(
                    op_cred, ["log", "show", "--context", "CELL-FIL", "--batch", batch_id],
                    "log.show", {**context, "batch": batch_id}, None, anchor_before=post_append_anc,
                )
                check_refusal("daemon.damaged_lookup", stop_rc, stopped, stop_ex, stop_ms, 4, {"FPLINE-REF-542"})
                caught = (
                    bad_rc == 0 and diagnosis.get("damage_class") == "F2(b):possibly_committed"
                    and diagnosis.get("damaged_seq") == prefix + 1 and diagnosis.get("auto_repaired") is False
                    and "quarantined_file" not in diagnosis and saved.read_bytes() == tail
                    and stop_rc == 4 and km._refusal_pair(stopped) == ("FPLINE-REF-542", "WriterDegraded")
                    and cli.current_anchor(op_cred) == post_append_anc and segment.read_bytes() == damaged
                )
                emit_bool("fault.corrupt_committed", caught, "caught", bad_ms + stop_ms, exec_rec=bad_ex,
                          refusal=diagnostic_refusal(corrupt),
                          inputs={"backend_manifest": backend_pin, "source_segment": tl.blake3_bytes(torn),
                                  "damaged_segment": tl.blake3_file(str(segment))})
                if not caught:
                    raise RuntimeError("ambiguous segment did not stop publication")

            # Repair prepare, unprepared-digest refusal, repair run, and idempotent replay.
            prep_key = f"fpline1:{WORLD}:rep:CELL-FIL:bd046plan1:NT:g0"
            rc_p, e_p, _, ex_p, ms_p = cli.invoke(
                op_cred,
                ["repair", "prepare", "--context", "CELL-FIL"],
                "repair.prepare",
                {"context": "CELL-FIL"},
                prep_key,
                anchor_before=post_append_anc,
            )
            plan_dig = str((e_p.get("data") or {}).get("plan_digest", ""))
            emit_bool(
                "daemon.repair_prepare",
                rc_p == 0 and len(plan_dig) == 64
                and (library is None or ((e_p.get("data") or {}).get("verified_prefix_seq") == prefix
                                         and segment.read_bytes() == damaged)),
                "accepted",
                ms_p,
                exec_rec=ex_p,
                reason=f"rc={rc_p} plan_dig={plan_dig!r}",
            )

            bogus_dig = "d" * 64
            bogus_key = f"fpline1:{WORLD}:rep:CELL-FIL:bd046bogus:NT:g0"
            rc_b, e_b, _, ex_b, ms_b = cli.invoke(
                op_cred,
                ["repair", "run", "--digest", bogus_dig],
                "repair.run",
                {"digest": bogus_dig},
                bogus_key,
                anchor_before=post_append_anc,
            )
            check_refusal(
                "daemon.repair_unprepared_digest",
                rc_b,
                e_b,
                ex_b,
                ms_b,
                exp_exit=3,
                exp_codes={"FPLINE-REF-201"},
                exp_case="UnpreparedRepairDigest",
            )

            run_key = f"fpline1:{WORLD}:rep:CELL-FIL:bd046run1:NT:g0"
            anc_pre_run = cli.current_anchor(op_cred)
            rc_r, e_r, _, ex_r, ms_r = cli.invoke(
                op_cred,
                ["repair", "run", "--digest", plan_dig],
                "repair.run",
                {"digest": plan_dig},
                run_key,
                anchor_before=anc_pre_run,
            )
            anc_post_run = e_r.get("anchor")
            emit_bool(
                "daemon.repair_run",
                rc_r == 0 and (e_r.get("data") or {}).get("already_prepared") is not True and bool(anc_post_run),
                "accepted",
                ms_r,
                exec_rec=ex_r,
                reason=f"rc={rc_r} data={e_r.get('data')!r}",
            )
            if library is not None:
                restored = segment.with_name("gen-000002.seg")
                def generations_match() -> bool:
                    return (
                        sorted(segment.parent.glob("gen-*.seg")) == [segment, restored]
                        and segment.read_bytes() == damaged and saved.read_bytes() == tail
                        and restored.read_bytes() == original
                    )

                checked_rc, checked, _, checked_ex, checked_ms = cli.invoke(
                    op_cred, verify, "log.verify", context, None, anchor_before=anc_post_run,
                )
                recheck = checked.get("data") or {}
                emit_bool("daemon.repair_retained", (
                    checked_rc == 0 and recheck.get("damage_class") == "healthy"
                    and recheck.get("verified_seq") == prefix and generations_match()
                ), "measured", checked_ms, exec_rec=checked_ex,
                    refusal=diagnostic_refusal(checked),
                    inputs={"recovered_segment": tl.blake3_bytes(original),
                            "forensic_segment": tl.blake3_file(str(segment))})

            rc_rep, e_rep, _, ex_rep, ms_rep = cli.invoke(
                op_cred,
                ["repair", "run", "--digest", plan_dig],
                "repair.run",
                {"digest": plan_dig},
                run_key,
                anchor_before=anc_post_run,
            )
            anc_post_rep = cli.current_anchor(op_cred)
            emit_bool(
                "daemon.repair_replay",
                rc_rep == 0 and (e_rep.get("data") or {}).get("already_prepared") is True
                and anc_post_rep == anc_post_run and (library is None or generations_match()),
                "already_prepared",
                ms_rep,
                exec_rec=ex_rep,
            )

            # 7. Prepare on CELL-FIL, advance non-degraded CELL-DEC via open.resolve -> 561 StaleAnchor on repair.run.
            # Note: ci_cred lacks RepairAdmin so daemon.repair_via_unauthorized_ci hits role-first 306 RoleNotHeld;
            # non-interactive RepairAdmin 309 MintSurface is asserted in gate_verbs_01_live_bd_102.rs.
            prep_key2 = f"fpline1:{WORLD}:rep:CELL-FIL:bd046plan2:NT:g0"
            rc_p2, e_p2, _, _, _ = cli.invoke(
                op_cred,
                ["repair", "prepare", "--context", "CELL-FIL"],
                "repair.prepare",
                {"context": "CELL-FIL"},
                prep_key2,
                anchor_before=anc_post_rep,
            )
            stale_plan = str((e_p2.get("data") or {}).get("plan_digest", "")) if rc_p2 == 0 else ""
            odr_key = f"fpline1:{WORLD}:odr:m0:OPEN-001:NT:g0"
            odr_ev = "e" * 64
            rc_adv, e_adv, _, _, _ = cli.invoke(
                owner_cred,
                ["open", "resolve", "--open-id", "OPEN-001", "--decision", "BD046_ADVANCE_HEAD", "--evidence", odr_ev],
                "open.resolve",
                {"open_id": "OPEN-001", "decision": "BD046_ADVANCE_HEAD", "evidence": odr_ev},
                odr_key,
                anchor_before=anc_post_rep,
            )
            anc_stale = e_adv.get("anchor") if rc_adv == 0 else None
            if rc_p2 != 0 or len(stale_plan) != 64 or rc_adv != 0 or not anc_stale or anc_stale == anc_post_rep:
                emit_bool(
                    "daemon.head_advance_then_run",
                    False,
                    "refused",
                    0.1,
                    reason=f"head-advance setup failed: rc_p2={rc_p2} rc_adv={rc_adv} pre={anc_post_rep!r} post={anc_stale!r}",
                )
            else:
                stale_key = f"fpline1:{WORLD}:rep:CELL-FIL:bd046runstale:NT:g0"
                rc_st, e_st, _, ex_st, ms_st = cli.invoke(
                    op_cred,
                    ["repair", "run", "--digest", stale_plan],
                    "repair.run",
                    {"digest": stale_plan},
                    stale_key,
                    anchor_before=anc_stale,
                )
                check_refusal("daemon.head_advance_then_run", rc_st, e_st, ex_st, ms_st, exp_exit=6, exp_codes={"FPLINE-REF-561"})

            ci_key = f"fpline1:{WORLD}:rep:CELL-FIL:bd046ci:NT:g0"
            rc_ci, e_ci, _, ex_ci, ms_ci = cli.invoke(
                ci_cred,
                ["repair", "run", "--digest", stale_plan or bogus_dig],
                "repair.run",
                {"digest": stale_plan or bogus_dig},
                ci_key,
                anchor_before=anc_stale or anc_post_rep,
            )
            check_refusal(
                "daemon.repair_via_unauthorized_ci",
                rc_ci,
                e_ci,
                ex_ci,
                ms_ci,
                exp_exit=7,
                exp_codes={"FPLINE-REF-306"},
            )

            # 8. The serving loop must already have exported the new cut.
            # Compare its bytes to the separate operator receipt at that cut.
            sn_path = data_dir / "public-snapshot.json"
            automatic = sn_path.read_bytes() if sn_path.is_file() else None
            rc_sn, e_sn, _, ex_sn, ms_sn = cli.invoke(
                op_cred,
                ["snapshot", "export-public"],
                "snapshot.export_public",
                {},
                None,
                anchor_before=anc_stale or anc_post_rep,
            )
            sn_data = e_sn.get("data") or {}
            cut = e_sn.get("anchor")
            sn_ok = False
            sn_raw = b""
            sn_json = {}
            if rc_sn == 0 and sn_path.is_file() and sn_data.get("snapshot_path") == str(sn_path):
                sn_raw = sn_path.read_bytes()
                sn_json = json.loads(sn_raw.decode("utf-8"))
                sn_ok = (
                    isinstance(sn_json, dict) and set(sn_json) == {"anchor", "lane", "stale", "projection_backend"}
                    and isinstance(cut, str) and cut == sn_json["anchor"] == anc_stale
                    and sn_json["projection_backend"] in ("fsqlite", "segments-only")
                    and tl.blake3_bytes(sn_raw) == f"blake3:{sn_data.get('snapshot_blake3', '')}"
                    and sn_json.get("lane") == "public"
                    and sn_json.get("stale") is True
                )
            emit_bool("daemon.snapshot_auto", sn_ok and automatic == sn_raw, "measured", ms_sn)
            emit_bool("daemon.snapshot_export", sn_ok, "accepted", ms_sn, exec_rec=ex_sn)

            # 9. Stop daemon cleanly and confirm §39.11 F1 daemon-down exit 4 (CLI) or connect refusal (socket).
            t_stop = time.monotonic_ns()
            km._stop_daemon(proc, abrupt=False)
            stop_ms = (time.monotonic_ns() - t_stop) / 1_000_000.0
            proc = None
            if fpline_bin:
                snapshot = ["--public-snapshot", str(sn_path)]
                rc, env, raw, ex, ms = cli.invoke(
                    op_cred, ["anchor", "show", "--anchor", str(cut)], "anchor.show",
                    {"anchor": cut}, None, extra_cli=snapshot, anchor_before=cut,
                )
                offline_ok = (
                    sn_ok and rc == 0 and _terminal(raw, env, "anchor.show", "result")
                    and env.get("anchor") == cut and env.get("refusal") is None
                    and env.get("data") == {
                        **sn_json, "snapshot_blake3": sn_data["snapshot_blake3"],
                        "served_offline_f1": True, "access_record_written": False, "untrusted": [],
                    }
                    and env["data"]["access_record_written"] is False
                    and env["data"]["served_offline_f1"] is True and env["data"]["stale"] is True
                )
                emit_bool("daemon.daemon_down.public", offline_ok, "accepted", ms, exec_rec=ex)
                for step, words, verb, key in [
                    ("daemon.daemon_down", ["doctor", "run"], "doctor.run", None),
                    ("daemon.daemon_down.other_cut", ["anchor", "show", "--anchor", str(anc)], "anchor.show", None),
                    ("daemon.daemon_down.latest", ["anchor", "show", "--latest"], "anchor.show", None),
                    ("daemon.daemon_down.write", ["repair", "prepare", "--context", "CELL-FIL"], "repair.prepare", prep_key),
                ]:
                    rc, env, raw, ex, ms = cli.invoke(
                        op_cred, words, verb, {}, key, extra_cli=snapshot, anchor_before=cut,
                    )
                    refused = (
                        rc == 4 and _terminal(raw, env, verb, "refusal")
                        and km._refusal_pair(env) == ("FPLINE-REF-542", SPEC_TITLES["FPLINE-REF-542"])
                        and env.get("anchor") is None and env.get("data") == {"untrusted": []}
                    )
                    emit_bool(step, refused, "refused", ms, exec_rec=ex,
                              refusal={"code": "FPLINE-REF-542", "title": SPEC_TITLES["FPLINE-REF-542"]} if refused else None)
            else:
                conn_refused = False
                try:
                    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
                        s.settimeout(2.0)
                        s.connect(str(sock_path))
                except OSError:
                    conn_refused = True
                emit_bool("daemon.daemon_down", conn_refused, "refused", stop_ms)
        except (RuntimeError, OSError, ValueError, subprocess.TimeoutExpired) as exc:
            # Process errors may include credentials or arbitrary output. Keep
            # the failure step reproducible without copying those bytes.
            step = "process.failure" if started else "daemon.start_daemon"
            emit_bool(step, False, "refused", (time.monotonic_ns() - t0) / 1_000_000.0,
                      reason=f"{step} failed ({type(exc).__name__})")
        finally:
            km._stop_daemon(proc)

    # Keep validated FAIL logs and their replay packs, including early exits.
    # A writer or validator error must leave any previous published log intact.
    destination = Path(out_log)
    with tempfile.NamedTemporaryFile(dir=destination.parent, prefix=".bd046_log.", delete=False) as f:
        staged = Path(f.name)
    summary = writer.finish_and_write(staged)
    raw_bytes = staged.read_bytes()
    expected_bins = {"fplined": fplined_dig}
    if fpline_dig is not None:
        expected_bins["fpline"] = fpline_dig
    log_dig, trace_dig = tl.validate_log_bytes(
        raw_bytes,
        expected_bead="BD-046",
        expected_bin_digests=expected_bins,
        log_path=staged,
        fault_library=library,
        require_fault_steps=frozenset(REPAIR_FAULTS) if library and summary["verdict"] == "PASS" else frozenset(),
    )
    if destination.is_symlink() or (destination.exists() and not destination.is_file()):
        raise RuntimeError("refusing non-regular log destination")
    end = writer.records[-1]
    if end["crash_pack"] is not None:
        tl.crash_pack_path(staged, end["run_id"]).replace(tl.crash_pack_path(destination, end["run_id"]))
    staged.replace(destination)
    out_summary = {
        "bead": "BD-046",
        "verdict": summary["verdict"],
        "steps_total": summary["steps_total"],
        "steps_pass": summary["steps_pass"],
        "steps_fail": summary["steps_fail"],
        "client_transport": "fpline-cli" if fpline_bin else "unix-socket-ndjson",
        "scope_note": "live_socket_doctor_repair_cursors_f1_subset",
        "registered_faults": library is not None,
        "raw_log_digest": log_dig,
        "trace_digest": trace_dig,
    }
    print(json.dumps(out_summary, sort_keys=True, separators=(",", ":")))
    return 0 if summary["verdict"] == "PASS" else 1


def main(argv: list[str]) -> int:
    if len(argv) != 5:
        sys.stderr.write("usage: fplined_doctor_repair.py <repo_root> <fplined_bin> <fpline_bin_or_empty> <out_log>\n")
        return 2
    try:
        return run_suite(argv[1], argv[2], argv[3], argv[4])
    except RuntimeError as exc:
        sys.stderr.write(f"fplined_doctor_repair: {exc}\n")
        return 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
