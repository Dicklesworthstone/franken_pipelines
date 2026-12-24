"""Real-binary BD-055 (DBF schedule extraction) + BD-058/BD-059 (CER CSV + boundary_coverage) E2E.

Drives compiled `fplined` + `fpline` over the live Unix socket through:
  1. Legacy FERC DBF schedule extraction via `fpline-filing::dbf::extract_dbf` (current + prior
     year rules, deleted row ignored) -> `filing.query` -> `replay.verify`.
  2. Negative DBF refusals: source SHA-256 mismatch (247), mapping pin mismatch (242), and
     scale-7 projection admission refusal (101) with zero ledger/projection poisoning.
  3. CER gas CSV `published_gas_v1` ingest (`fpline-harvest::cer::CerGasSnapshot::parse`) for
     rev 1 (gap on 2024-01-02) and rev 2 (complete 3-day window).
  4. Live `ratebase.screen --recipe boundary_coverage` over persisted `CELL-FIL` CAS bytes
     running `CerGasHistory::{project_coverage, project_series, project_vintage_diff}`,
     `CerGasSnapshot::check_heat`, and `fpline-filing::boundary_coverage::project_cer_series`,
     including earlier `--as-of` anchor cut isolation.
  5. Negative CER CSV refusals: SHA-256 mismatch (247) and schema header drift (242).
"""

from __future__ import annotations

import hashlib
import json
import os
import struct
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path
from typing import Any

import keys_m0_matrix as km
import testlog_v1 as tl

WORLD = km.WORLD
FAULT_LIB_DIGEST = tl.blake3_bytes(b"bd055.058.dbf_cer_fault_lib.v1")
CER_HEADER = (
    "Date,Day,Month,Year,Company,Pipeline,Key Point,Latitude,Longitude,"
    "Direction Of Flow,Trade Type,Capacity (1000 m3/d),Throughput (1000 m3/d),Throughput (GJ/d)\r\n"
)


def _registered_refusal(repo_root: Path, code: int) -> dict[str, str]:
    """The refusal as registries/refusals.toml names it. V-09 checks a logged title against that row."""
    rid = f"FPLINE-REF-{code}"
    rows = tomllib.loads((repo_root / "registries" / "refusals.toml").read_text())["refusal"]
    return {"code": rid, "title": next(row["name"] for row in rows if row["id"] == rid)}


def _short_tmp_parent() -> str | None:
    return "/tmp" if os.path.isdir("/tmp") else None


def _build_dbf(rows: list[tuple[int, int, int, str, str, bool]], cur_dec: int = 2) -> bytes:
    fields = [
        ("RESP_ID", b"N", 6, 0),
        ("YEAR", b"N", 4, 0),
        ("ROW", b"N", 4, 0),
        ("CURRENT", b"N", 14, cur_dec),
        ("PRIOR", b"N", 14, 2),
    ]
    header_len = 32 + len(fields) * 32 + 1
    rec_len = 1 + sum(f[2] for f in fields)
    out = bytearray(32)
    out[0] = 0x03
    struct.pack_into("<IHH", out, 4, len(rows), header_len, rec_len)
    offset = 1
    for name, ftype, width, dec in fields:
        desc = bytearray(32)
        nb = name.encode("ascii")
        desc[: len(nb)] = nb
        desc[11] = ftype[0]
        struct.pack_into("<I", desc, 12, offset)
        desc[16] = width
        desc[17] = dec
        out.extend(desc)
        offset += width
    out.append(0x0D)
    for resp, yr, row, cur, prior, deleted in rows:
        flag = "*" if deleted else " "
        rec = f"{flag}{resp:6d}{yr:4d}{row:4d}{cur:>14}{prior:>14}".encode("ascii")
        assert len(rec) == rec_len
        out.extend(rec)
    return bytes(out)


def _run_suite(repo_root: Path, out_log: Path, fplined_bin: str, fpline_bin: str) -> dict[str, Any]:
    os.environ.setdefault("FPLINE_RUNNER_OPERATOR", "owner")
    os.environ.setdefault("FPLINE_RUNNER_MODEL_FAMILY", "gemini")
    os.environ.setdefault("FPLINE_RUNNER_ODR", "odr_open_001_b_20261202_01")

    fplined_dig = tl.blake3_file(fplined_bin)
    fpline_dig = tl.blake3_file(fpline_bin) if fpline_bin else None
    lock_dig = tl.blake3_file(str(repo_root / "franken-stack.lock"))
    reg_dig = tl.blake3_file(str(repo_root / "registries" / "gates.toml"))
    fix_dig = tl.blake3_bytes(b"bd055.058.dbf_cer_fixture.v1")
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
        bead="BD-055",
        repo_root=str(repo_root),
        script_path=str(repo_root / "tests" / "e2e" / "bd055_058_filing_cer_ingest"),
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
            expected={"t": "bool", "v": True, "src": "spec:BD-055"},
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

    with tempfile.TemporaryDirectory(prefix="fpl_bd055_", dir=_short_tmp_parent()) as td:
        root = Path(td)
        data_dir = root / "node"
        data_dir.mkdir()
        sock = root / "fplined.sock"
        op_cred = root / "op.cred.json"
        owner_cred = root / "owner.cred.json"
        ci_cred = root / "ci.cred.json"

        dbf_bytes = _build_dbf(
            [
                (118, 2024, 110, "12345.67", "9876.54", False),
                (118, 2024, 110, "99999.99", "8888.88", True),  # deleted row retained only as evidence
            ]
        )
        dbf_path = root / "f6_p700.dbf"
        dbf_path.write_bytes(dbf_bytes)
        dbf_sha = hashlib.sha256(dbf_bytes).hexdigest()

        sched_map = {
            "table": "F6_P700_SYNTH",
            "respondent": 118,
            "report_year": 2024,
            "respondent_field": "RESP_ID",
            "report_year_field": "YEAR",
            "row_field": "ROW",
            "require_complete": True,
            "rules": [
                {
                    "id": "p700.l11.cur",
                    "form": "6",
                    "page": "700",
                    "line": "11",
                    "column": "b",
                    "row": 110,
                    "value_field": "CURRENT",
                    "period": "current",
                    "unit": "USD",
                    "currency": "USD",
                },
                {
                    "id": "p700.l11.prior",
                    "form": "6",
                    "page": "700",
                    "line": "11",
                    "column": "c",
                    "row": 110,
                    "value_field": "PRIOR",
                    "period": "prior",
                    "unit": "USD",
                    "currency": "USD",
                },
            ],
        }
        map_path = root / "sched_map.json"
        map_path.write_text(json.dumps(sched_map), encoding="utf-8")

        bad_pin_map = dict(sched_map)
        bad_pin_map["expected_mapping_sha256"] = "1" * 64
        bad_pin_path = root / "bad_pin_map.json"
        bad_pin_path.write_text(json.dumps(bad_pin_map), encoding="utf-8")

        dbf_scale7 = _build_dbf([(118, 2024, 110, "12.1234567", "98.12", False)], cur_dec=7)
        dbf_scale7_path = root / "scale7.dbf"
        dbf_scale7_path.write_bytes(dbf_scale7)

        cer_v1 = (
            CER_HEADER
            + "2024-01-01,1,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,100.0,3800.0\r\n"
            + "2024-01-03,3,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,110.0,4180.0\r\n"
        )
        cer_v2 = (
            CER_HEADER
            + "2024-01-01,1,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,100.0,3800.0\r\n"
            + "2024-01-02,2,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,105.0,3990.0\r\n"
            + "2024-01-03,3,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,110.0,4180.0\r\n"
        )
        cer_drift = "WrongHeader,Company\r\n2024-01-01,Foothills\r\n"
        cer_v1_path = root / "cer_v1.csv"
        cer_v2_path = root / "cer_v2.csv"
        cer_drift_path = root / "cer_drift.csv"
        cer_v1_path.write_bytes(cer_v1.encode("utf-8"))
        cer_v2_path.write_bytes(cer_v2.encode("utf-8"))
        cer_drift_path.write_bytes(cer_drift.encode("utf-8"))
        cer_v1_sha = hashlib.sha256(cer_v1.encode("utf-8")).hexdigest()
        cer_v2_sha = hashlib.sha256(cer_v2.encode("utf-8")).hexdigest()

        proc: subprocess.Popen[bytes] | None = None
        try:
            proc = km._start_daemon(fplined_bin, data_dir, sock, op_cred, owner_cred, ci_cred)
            cli = km.Client(sock, fpline_bin, fpline_dig)

            # 1. Live DBF mapped extraction (BD-055).
            dbf_key = f"fpline1:{WORLD}:fil:C000118:dbf_p700_2024:FY2024:g0"
            rc, dbf_env, _, ex_dbf, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "dbf",
                    "--raw-dbf-file", str(dbf_path),
                    "--schedule-map-file", str(map_path),
                    "--company-id", "C000118",
                    "--expected-sha256", dbf_sha,
                    "--require-complete",
                ],
                "filing.ingest",
                {
                    "record_kind": "dbf",
                    "dbf_hex": dbf_bytes.hex(),
                    "schedule_map": sched_map,
                    "company_id": "C000118",
                    "expected_sha256": dbf_sha,
                    "require_complete": True,
                },
                dbf_key,
            )
            dd = dbf_env.get("data") or {}
            step_ok(
                "dbf.ingest_mapped", ms,
                rc == 0 and dd.get("engine") == "fpline-filing::dbf::extract_dbf"
                and dd.get("projected_fact_count") == 2 and dd.get("cell_count") == 2,
                "accepted", f"mapped DBF ingest failed: {dbf_env}", ex_dbf,
            )

            # 2. Query projected DBF facts (current 2024 + prior 2023) and verify replay!
            rc, q_env, _, ex_q, ms = cli.invoke(
                op_cred, ["filing", "query", "--company-id", "C000118"], "filing.query", {"company_id": "C000118"}, None
            )
            q_rows = (q_env.get("data") or {}).get("rows") or []
            years = sorted(int(r.get("report_year", 0)) for r in q_rows)
            step_ok(
                "dbf.filing_query_projected", ms,
                rc == 0 and len(q_rows) == 2 and years == [2023, 2024],
                "accepted", f"unexpected DBF projected rows: {q_env}", ex_q,
            )

            rc, rv_env, _, ex_rv, ms = cli.invoke(op_cred, ["replay", "verify"], "replay.verify", {}, None)
            rvd = rv_env.get("data") or {}
            dig_before_faults = str(rvd.get("projection_digest", ""))
            step_ok(
                "dbf.replay_verify", ms,
                rc == 0 and rvd.get("verified") is True and rvd.get("live_projection_matched") is True and len(dig_before_faults) == 64,
                "accepted", f"replay.verify failed: {rv_env}", ex_rv,
            )

            # 3. Negative DBF refusals: SHA-256 mismatch (247), mapping pin mismatch (242), scale-7 poisoning wall (101).
            rc, dbf_247, _, ex_247, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "dbf",
                    "--raw-dbf-file", str(dbf_path), "--schedule-map-file", str(map_path),
                    "--expected-sha256", "f" * 64,
                ],
                "filing.ingest",
                {"record_kind": "dbf", "dbf_hex": dbf_bytes.hex(), "schedule_map": sched_map, "expected_sha256": "f" * 64},
                None,
            )
            step_ok(
                "dbf.fault_sha256_247", ms,
                rc == 3 and (dbf_247.get("refusal") or {}).get("code") == "FPLINE-REF-247",
                "caught", f"expected 247 on DBF sha mismatch: rc={rc} env={dbf_247}", ex_247,
                refusal=_registered_refusal(repo_root, 247),
                fault={"class": "dbf_source_sha256_mismatch", "library": FAULT_LIB_DIGEST, "trial": 0, "control": "dbf.source_sha256_pin"},
            )

            rc, dbf_242, _, ex_242, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "dbf",
                    "--raw-dbf-file", str(dbf_path), "--schedule-map-file", str(bad_pin_path),
                ],
                "filing.ingest",
                {"record_kind": "dbf", "dbf_hex": dbf_bytes.hex(), "schedule_map": bad_pin_map},
                None,
            )
            step_ok(
                "dbf.fault_mapping_pin_242", ms,
                rc == 3 and (dbf_242.get("refusal") or {}).get("code") == "FPLINE-REF-242",
                "caught", f"expected 242 on DBF mapping pin mismatch: rc={rc} env={dbf_242}", ex_242,
                refusal=_registered_refusal(repo_root, 242),
                fault={"class": "dbf_mapping_sha256_mismatch", "library": FAULT_LIB_DIGEST, "trial": 1, "control": "dbf.mapping_pin"},
            )

            rc, dbf_101, _, ex_101, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "dbf",
                    "--raw-dbf-file", str(dbf_scale7_path), "--schedule-map-file", str(map_path),
                ],
                "filing.ingest",
                {"record_kind": "dbf", "dbf_hex": dbf_scale7.hex(), "schedule_map": sched_map},
                None,
            )
            step_ok(
                "dbf.fault_scale7_refused_101", ms,
                rc == 3 and (dbf_101.get("refusal") or {}).get("code") == "FPLINE-REF-101",
                "caught", f"expected 101 on scale-7 DBF cell: rc={rc} env={dbf_101}", ex_101,
                refusal=_registered_refusal(repo_root, 101),
                fault={"class": "dbf_scale7_projection_guard", "library": FAULT_LIB_DIGEST, "trial": 2, "control": "projection.pre_validate_scale"},
            )

            rc, rv_post, _, ex_rvp, ms = cli.invoke(op_cred, ["replay", "verify"], "replay.verify", {}, None)
            step_ok(
                "dbf.no_poisoning_after_faults", ms,
                rc == 0 and (rv_post.get("data") or {}).get("projection_digest") == dig_before_faults,
                "accepted", f"projection mutated after refused DBF writes: {rv_post}", ex_rvp,
            )

            # 4. Live CER CSV v1 ingest (gap on 2024-01-02) + boundary_coverage screen (BD-058 / BD-059).
            cer_k1 = f"fpline1:{WORLD}:fil:CER0001:foothills_rev1:FY2024:g0"
            rc, c1_env, _, ex_c1, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "cer_csv",
                    "--raw-csv-file", str(cer_v1_path),
                    "--source-key", "cer.throughput.foothills-daily-gas",
                    "--revision", "1",
                    "--publication-unix-secs", "1736000000",
                    "--retrieved-at-unix-secs", "1736000100",
                    "--expected-sha256", cer_v1_sha,
                ],
                "filing.ingest",
                {
                    "record_kind": "cer_csv", "raw_csv": cer_v1,
                    "source_key": "cer.throughput.foothills-daily-gas", "revision": 1,
                    "publication_unix_secs": 1736000000, "retrieved_at_unix_secs": 1736000100,
                    "expected_sha256": cer_v1_sha,
                },
                cer_k1,
            )
            c1d = c1_env.get("data") or {}
            anc_v1 = str(c1_env.get("anchor", ""))
            step_ok(
                "cer.ingest_rev1_with_gap", ms,
                rc == 0 and c1d.get("engine") == "fpline-harvest::cer::CerGasSnapshot::parse"
                and c1d.get("row_count") == 2 and c1d.get("series_count") == 1 and anc_v1.startswith("anc_"),
                "accepted", f"CER rev1 ingest failed: {c1_env}", ex_c1,
            )

            base_screen_cli = [
                "ratebase", "screen", "--recipe", "boundary_coverage",
                "--source-key", "cer.throughput.foothills-daily-gas",
                "--company", "Foothills", "--pipeline", "Foothills", "--point", "Monchy",
                "--direction", "export", "--trade-type", "int-export",
                "--start-date", "2024-01-01", "--end-date", "2024-01-04",
            ]
            base_screen_wire = {
                "recipe": "boundary_coverage",
                "source_key": "cer.throughput.foothills-daily-gas",
                "company": "Foothills", "pipeline": "Foothills", "point": "Monchy",
                "direction": "export", "trade_type": "int-export",
                "start_date": "2024-01-01", "end_date": "2024-01-04",
            }
            rc, s1_env, _, ex_s1, ms = cli.invoke(op_cred, base_screen_cli, "ratebase.screen", base_screen_wire, None)
            s1d = s1_env.get("data") or {}
            gaps = s1d.get("missing_windows") or []
            step_ok(
                "cer.screen_rev1_gap_detected", ms,
                rc == 0 and s1d.get("is_complete") is False and s1d.get("complete_days") == 2
                and s1d.get("total_days") == 3
                and gaps == [{"start": "2024-01-02", "end_exclusive": "2024-01-03"}],
                "accepted", f"CER rev1 coverage gap mismatch: {s1_env}", ex_s1,
            )

            # 5. Live CER CSV v2 ingest (fills 2024-01-02) + full boundary_coverage + heat check + vintage diff!
            cer_k2 = f"fpline1:{WORLD}:fil:CER0001:foothills_rev2:FY2024:g0"
            rc, c2_env, _, ex_c2, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "cer_csv",
                    "--raw-csv-file", str(cer_v2_path),
                    "--source-key", "cer.throughput.foothills-daily-gas",
                    "--revision", "2",
                    "--publication-unix-secs", "1736100000",
                    "--retrieved-at-unix-secs", "1736100100",
                    "--expected-sha256", cer_v2_sha,
                ],
                "filing.ingest",
                {
                    "record_kind": "cer_csv", "raw_csv": cer_v2,
                    "source_key": "cer.throughput.foothills-daily-gas", "revision": 2,
                    "publication_unix_secs": 1736100000, "retrieved_at_unix_secs": 1736100100,
                    "expected_sha256": cer_v2_sha,
                },
                cer_k2,
            )
            step_ok(
                "cer.ingest_rev2_complete", ms,
                rc == 0 and (c2_env.get("data") or {}).get("row_count") == 3,
                "accepted", f"CER rev2 ingest failed: {c2_env}", ex_c2,
            )

            s2_cli = base_screen_cli + [
                "--last-complete-year", "2024",
                "--fixed-heat-gj-per-1000m3", "38",
                "--compare-revision", "1",
                "--cut-unix-secs", "1740000000",
            ]
            s2_wire = dict(base_screen_wire)
            s2_wire.update({
                "last_complete_year": 2024,
                "fixed_heat_gj_per_1000m3": "38",
                "compare_revision": 1,
                "cut_unix_secs": "1740000000",
            })
            rc, s2_env, _, ex_s2, ms = cli.invoke(op_cred, s2_cli, "ratebase.screen", s2_wire, None)
            s2d = s2_env.get("data") or {}
            step_ok(
                "cer.screen_rev2_boundary_heat_diff", ms,
                rc == 0 and s2d.get("is_complete") is True and s2d.get("complete_days") == 3
                and s2d.get("boundary_day_count") == 3 and s2d.get("boundary_energy_gj_num") == "11970"
                and s2d.get("boundary_energy_gj_den") == "1" and s2d.get("heat_within_tolerance") == 3
                and s2d.get("heat_outside_tolerance") == 0 and s2d.get("vintage_diff_changed_days") == 1
                and s2d.get("vintage_diff_lineage_changed") is True,
                "accepted", f"CER rev2 boundary/heat/diff mismatch: {s2_env}", ex_s2,
            )

            # 6. Historical --as-of cut pinned at anc_v1 still sees ONLY rev 1 (no lookahead!).
            asof_cli = base_screen_cli + ["--as-of", anc_v1, "--cut-unix-secs", "1736050000"]
            asof_wire = dict(base_screen_wire)
            asof_wire.update({"as_of": anc_v1, "cut_unix_secs": "1736050000"})
            rc, s_old, _, ex_old, ms = cli.invoke(op_cred, asof_cli, "ratebase.screen", asof_wire, None)
            oldd = s_old.get("data") or {}
            step_ok(
                "cer.as_of_anchor_cut_isolation", ms,
                rc == 0 and oldd.get("current_revision") == 1 and oldd.get("is_complete") is False,
                "accepted", f"as-of cut leaked rev 2: {s_old}", ex_old,
            )

            # 7. Negative CER CSV refusals: SHA-256 mismatch (247) and schema drift (242).
            rc, c_247, _, ex_c247, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "cer_csv",
                    "--raw-csv-file", str(cer_v1_path),
                    "--source-key", "cer.throughput.foothills-daily-gas",
                    "--expected-sha256", "e" * 64,
                ],
                "filing.ingest",
                {"record_kind": "cer_csv", "raw_csv": cer_v1, "source_key": "cer.throughput.foothills-daily-gas", "expected_sha256": "e" * 64},
                None,
            )
            step_ok(
                "cer.fault_sha256_247", ms,
                rc == 3 and (c_247.get("refusal") or {}).get("code") == "FPLINE-REF-247",
                "caught", f"expected 247 on CER sha mismatch: rc={rc} env={c_247}", ex_c247,
                refusal=_registered_refusal(repo_root, 247),
                fault={"class": "cer_source_sha256_mismatch", "library": FAULT_LIB_DIGEST, "trial": 3, "control": "cer.sha256_pin"},
            )

            rc, c_242, _, ex_c242, ms = cli.invoke(
                op_cred,
                [
                    "filing", "ingest", "--record-kind", "cer_csv",
                    "--raw-csv-file", str(cer_drift_path),
                    "--source-key", "cer.throughput.foothills-daily-gas",
                ],
                "filing.ingest",
                {"record_kind": "cer_csv", "raw_csv": cer_drift, "source_key": "cer.throughput.foothills-daily-gas"},
                None,
            )
            step_ok(
                "cer.fault_schema_drift_242", ms,
                rc == 3 and (c_242.get("refusal") or {}).get("code") == "FPLINE-REF-242",
                "caught", f"expected 242 on CER schema drift: rc={rc} env={c_242}", ex_c242,
                refusal=_registered_refusal(repo_root, 242),
                fault={"class": "cer_schema_header_drift", "library": FAULT_LIB_DIGEST, "trial": 4, "control": "cer.published_gas_v1_header"},
            )
        finally:
            km._stop_daemon(proc, abrupt=False)

    rcpt = writer.finish_and_write(str(out_log))
    return {
        "bead": "BD-055",
        "covers": ["BD-055", "BD-058", "BD-059"],
        "client_transport": "fpline-cli" if fpline_bin else "raw-unix-socket",
        "log_digest": rcpt["log_digest"],
        "trace_digest": rcpt["trace_digest"],
        "verdict": rcpt["verdict"],
    }


def main() -> int:
    if len(sys.argv) != 5:
        sys.stderr.write("usage: bd055_058_filing_cer_ingest.py <repo_root> <out_log> <fplined_bin> <fpline_bin_or_empty>\n")
        return 2
    try:
        summary = _run_suite(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], sys.argv[4])
    except Exception as exc:
        sys.stderr.write(f"bd055_058_filing_cer_ingest: {exc}\n")
        return 1
    sys.stdout.write(json.dumps(summary, sort_keys=True, separators=(",", ":")) + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
