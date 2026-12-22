"""BD-243 (GATE-SPEC-02) & BD-421 end-to-end offline specification bundle verification driver."""

import hashlib
import json
import os
import re
import shutil
import sys
import tempfile

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]
GATE_ID = "GATE-SPEC-02"


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return "sha256:" + h.hexdigest()


def parse_json(raw: str) -> dict:
    try:
        obj = json.loads(raw)
        return obj if isinstance(obj, dict) else {}
    except Exception:
        return {}


def clip(text: str) -> str:
    """A failure reason within the log's 512-byte limit."""
    return text.encode("utf-8")[:512].decode("utf-8", "ignore")


# The planted faults, in trial order: (step, seed, owning object the refusal must name).
SEEDS = [
    ("seeded_regression.c01", "C-01", "LegalProposition:negotiated_rate_legality"),
    ("seeded_regression.p03_reg", "P-03-reg", "EquationSet:LAW-HYD-FRICTION"),
    ("seeded_regression.p03_re2000", "P-03-re2000", "EquationSet:LAW-HYD-FRICTION"),
    ("seeded_regression.a04", "A-04", "BuildProfile:optional_feature_admission"),
]
REBIND = ("transcript.capture.verify", "unreviewed_transcript_rebind", "transcript.capture.verify")
MUTATION_LIBRARY = tl.blake3_bytes(tl.canonical_json([*SEEDS, REBIND]).encode("utf-8"))


bin_digest = tl.blake3_file(XTASK_BIN)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
plan_digest = tl.blake3_file(fpath("COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"))
open_digest = tl.blake3_file(fpath("registries/open.toml"))
b7_digest = sha256_file(fpath("planning/PLAN_SPINE_D_B7_FINAL.md"))
am43_digest = sha256_file(fpath("planning/review/R5-sims/P4/e12_crps_types.out"))
p03_out_digest = sha256_file(fpath("planning/review/R5-sims/P3a/p02_p03_p04_checks.out"))
git_label, commit_dig = tl.commit_digest(REPO_ROOT, [stack_lock_digest, plan_digest, open_digest])

writer = tl.TestlogWriter(
    bead="BD-243",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "b7_final": b7_digest,
        "commit": commit_dig,
        "fixtures": am43_digest,
        "mutation_library": MUTATION_LIBRARY,
        "open_registry": open_digest,
        "plan": plan_digest,
        "registry": open_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

with tempfile.TemporaryDirectory(prefix="fpline-bd243-sandbox-") as sandbox:
    bundle_tar = os.path.join(sandbox, "spec-m0-baseline.tar")
    receipt_path = os.path.join(sandbox, "receipt.json")

    # 1. Build deterministic .tar archive from workspace, then run strictly offline from sandbox cwd.
    bld_proc, bld_exec, bld_dt = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        [
            "spec-bundle",
            "build",
            "--root",
            REPO_ROOT,
            "--out",
            bundle_tar,
            "--bundle-id",
            "spec-m0-e2e",
            "--json",
        ],
        REPO_ROOT,
    )
    bld_json = parse_json(bld_proc.stdout)
    tar_exists = os.path.isfile(bundle_tar)
    bundle_digest = tl.blake3_file(bundle_tar) if tar_exists else tl.blake3_bytes(b"missing-bundle")
    bld_ok = bld_proc.returncode == 0 and bld_json.get("ok") is True and tar_exists
    writer.emit(
        step="build_bundle",
        gate=GATE_ID,
        inputs={"bin:xtask": bin_digest, "bundle": bundle_digest, "plan": plan_digest},
        expected={"t": "bool", "v": True, "src": "spec:BD-243"},
        observed={"t": "bool", "v": bld_ok},
        cmp_op="eq",
        verdict="PASS" if bld_ok else "FAIL",
        decision="accepted" if bld_ok else "refused",
        reason=None if bld_ok else f"rc={bld_proc.returncode}",
        refusal=None,
        fault=None,
        exec_rec=bld_exec,
        elapsed_ms=bld_dt,
    )

    # 2. Offline resolve & full verification from fresh sandbox with ONLY the .tar archive (no workspace cwd).
    ver_proc, ver_exec, ver_dt = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["spec-bundle", "verify", bundle_tar, "--receipt-out", receipt_path, "--json"],
        sandbox,
    )
    ver_json = parse_json(ver_proc.stdout)
    resolve_ok = (
        ver_proc.returncode == 0
        and ver_json.get("passed") is True
        and ver_json.get("precedence_ok") is True
        and ver_json.get("frozen_stats_ok") is True
        and ver_json.get("owner_checks_passed") == 15
        and os.path.isfile(receipt_path)
    )
    writer.emit(
        step="resolve",
        gate=GATE_ID,
        inputs={"bin:xtask": bin_digest, "bundle": bundle_digest, "b7_final": b7_digest},
        expected={"t": "str", "v": "passed=True:owners=15", "src": "spec:BD-243"},
        observed={
            "t": "str",
            "v": f"passed={ver_json.get('passed')}:owners={ver_json.get('owner_checks_passed')}",
        },
        cmp_op="eq",
        verdict="PASS" if resolve_ok else "FAIL",
        decision="accepted" if resolve_ok else "refused",
        reason=None if resolve_ok else clip(f"rc={ver_proc.returncode} failures={ver_json.get('failures')}"),
        refusal=None,
        fault=None,
        exec_rec=ver_exec,
        elapsed_ms=ver_dt,
    )

    # 3. Three GATE-SPEC-02 seeded semantic regressions, one at a time (including both P-03 variants).
    for trial_idx, (step_name, seed_id, expected_owner) in enumerate(SEEDS, 1):
        sp, sexec, sdt = tl.run_binary(
            "xtask",
            XTASK_BIN,
            bin_digest,
            ["spec-bundle", "verify", bundle_tar, "--seed-regression", seed_id, "--json"],
            sandbox,
        )
        sj = parse_json(sp.stdout)
        mismatches = sj.get("semantic_mismatches") or []
        obs_owner = mismatches[0].get("owning_object") if mismatches else "none"
        caught = sp.returncode == 1 and sj.get("passed") is False and obs_owner == expected_owner
        writer.emit(
            step=step_name,
            gate=GATE_ID,
            inputs={"bin:xtask": bin_digest, "bundle": bundle_digest},
            expected={"t": "str", "v": expected_owner, "src": "spec:BD-243"},
            observed={"t": "str", "v": str(obs_owner)},
            cmp_op="eq",
            verdict="PASS" if caught else "FAIL",
            decision="refused" if caught else "missed",
            reason=None if caught else f"seed={seed_id} rc={sp.returncode} obs={obs_owner}",
            refusal=None,
            fault={
                "class": "seeded_semantic_regression",
                "library": MUTATION_LIBRARY,
                "trial": trial_idx,
                "control": expected_owner if caught else "missed",
            },
            exec_rec=sexec,
            elapsed_ms=sdt,
        )

    # 4. Reproduction sweep & offline explain of historical_report_only claim.
    exp_proc, exp_exec, exp_dt = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["spec-bundle", "explain", bundle_tar, "B7:page700-staging-probe", "--json"],
        sandbox,
    )
    exp_json = parse_json(exp_proc.stdout)
    repro_ok = (
        resolve_ok
        and ver_json.get("computations_reproduced") == 3
        and ver_json.get("computations_historical_only") == 1
        and exp_proc.returncode == 0
        and exp_json.get("replay_status") == "historical_report_only"
        and bool(exp_json.get("reason"))
    )
    writer.emit(
        step="reproduce",
        gate=GATE_ID,
        inputs={"bin:xtask": bin_digest, "bundle": bundle_digest, "am43": am43_digest, "p03": p03_out_digest},
        expected={"t": "str", "v": "repro=3:hist=1:historical_report_only", "src": "oracle:BD-243"},
        observed={
            "t": "str",
            "v": f"repro={ver_json.get('computations_reproduced')}:hist={ver_json.get('computations_historical_only')}:{exp_json.get('replay_status')}",
        },
        cmp_op="eq",
        verdict="PASS" if repro_ok else "FAIL",
        decision="measured" if repro_ok else "refused",
        reason=None if repro_ok else f"explain rc={exp_proc.returncode}",
        refusal=None,
        fault=None,
        exec_rec=exp_exec,
        elapsed_ms=exp_dt,
    )

    # 5. Authored OPEN replay check + three negative OPEN faults (digest mismatch, omitted view, substituted renderer).
    open_dir_base = os.path.join(sandbox, "open_dir_base")
    bd_proc, _, _ = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["spec-bundle", "build", "--root", REPO_ROOT, "--out", open_dir_base, "--bundle-id", "spec-open-test", "--json"],
        REPO_ROOT,
    )
    open_faults_caught = 0
    open_exec = None
    open_dt = 1.0
    if bd_proc.returncode == 0 and os.path.isdir(open_dir_base):
        # Fault A: mismatched authored OPEN digest (valid 64-hex but wrong digest)
        d_a = os.path.join(sandbox, "open_fault_a")
        shutil.copytree(open_dir_base, d_a)
        mp_a = os.path.join(d_a, "bundle.toml")
        with open(mp_a, "r", encoding="utf-8") as fh:
            txt_a = fh.read()
        mut_a = re.sub(
            r'authored_open_sha256 = "[0-9a-f]{64}"',
            'authored_open_sha256 = "' + ("0" * 64) + '"',
            txt_a,
            count=1,
        )
        with open(mp_a, "w", encoding="utf-8") as fh:
            fh.write(mut_a)
        pa, open_exec, open_dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, ["spec-bundle", "verify", d_a, "--json"], sandbox)
        if pa.returncode == 1 and parse_json(pa.stdout).get("open_replay_ok") is False:
            open_faults_caught += 1

        # Fault B: omitted filtered OPEN output (never copied into fault dir)
        d_b = os.path.join(sandbox, "open_fault_b")
        shutil.copytree(open_dir_base, d_b, ignore=shutil.ignore_patterns("open_blocking_m0.md"))
        pb, _, _ = tl.run_binary("xtask", XTASK_BIN, bin_digest, ["spec-bundle", "verify", d_b, "--json"], sandbox)
        if pb.returncode == 1 and parse_json(pb.stdout).get("open_replay_ok") is False:
            open_faults_caught += 1

        # Fault C: substituted renderer receipt
        d_c = os.path.join(sandbox, "open_fault_c")
        shutil.copytree(open_dir_base, d_c)
        mp_c = os.path.join(d_c, "bundle.toml")
        with open(mp_c, "r", encoding="utf-8") as fh:
            txt_c = fh.read()
        with open(mp_c, "w", encoding="utf-8") as fh:
            fh.write(txt_c.replace("open-renderer/v1", "rogue-renderer/v99"))
        pc, _, _ = tl.run_binary("xtask", XTASK_BIN, bin_digest, ["spec-bundle", "verify", d_c, "--json"], sandbox)
        if pc.returncode == 1 and parse_json(pc.stdout).get("open_replay_ok") is False:
            open_faults_caught += 1

    open_ok = ver_json.get("open_replay_ok") is True and open_faults_caught == 3
    writer.emit(
        step="open.replay.verify",
        gate=GATE_ID,
        inputs={"bin:xtask": bin_digest, "bundle": bundle_digest, "open_registry": open_digest},
        expected={"t": "str", "v": "clean=True:faults=3", "src": "spec:BD-243"},
        observed={"t": "str", "v": f"clean={ver_json.get('open_replay_ok')}:faults={open_faults_caught}"},
        cmp_op="eq",
        verdict="PASS" if open_ok else "FAIL",
        decision="accepted" if open_ok else "refused",
        reason=None if open_ok else f"open_faults_caught={open_faults_caught}",
        refusal=None,
        fault=None,
        exec_rec=open_exec,
        elapsed_ms=open_dt,
    )

    # 6. Transcript custody steps: original digests, AM-43 v1 annotation, and P-03 unreviewed rebind refusal.
    tdetails = ver_json.get("transcript_details") or []
    orig_ok = (
        ver_json.get("transcript_custody_ok") is True
        and any("transcript.original.verify AM-43" in d for d in tdetails)
        and any("transcript.original.verify P-03" in d for d in tdetails)
    )
    writer.emit(
        step="transcript.original.verify",
        gate=GATE_ID,
        inputs={"am43": am43_digest, "bundle": bundle_digest, "p03": p03_out_digest},
        expected={"t": "bool", "v": True, "src": "oracle:BD-243"},
        observed={"t": "bool", "v": orig_ok},
        cmp_op="eq",
        verdict="PASS" if orig_ok else "FAIL",
        decision="accepted" if orig_ok else "refused",
        reason=None if orig_ok else clip(f"details={tdetails}"),
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=1.0,
    )

    ann_ok = any("transcript.annotation.verify AM-43 v1" in d for d in tdetails)
    writer.emit(
        step="transcript.annotation.verify",
        gate=GATE_ID,
        inputs={"am43": am43_digest, "bundle": bundle_digest},
        expected={"t": "bool", "v": True, "src": "spec:BD-243"},
        observed={"t": "bool", "v": ann_ok},
        cmp_op="eq",
        verdict="PASS" if ann_ok else "FAIL",
        decision="accepted" if ann_ok else "refused",
        reason=None if ann_ok else clip(f"details={tdetails}"),
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=1.0,
    )

    rebind_refused = False
    cap_exec = None
    cap_dt = 1.0
    if bd_proc.returncode == 0 and os.path.isdir(open_dir_base):
        d_reb = os.path.join(sandbox, "p03_rebound_unreviewed")
        shutil.copytree(open_dir_base, d_reb)
        mp_r = os.path.join(d_reb, "bundle.toml")
        with open(mp_r, "r", encoding="utf-8") as fh:
            txt_r = fh.read()
        with open(mp_r, "w", encoding="utf-8") as fh:
            fh.write(
                txt_r.replace(
                    'p03_rebound_status = "awaiting_reviewed_capture"',
                    'p03_rebound_status = "rebound"',
                )
            )
        pr, cap_exec, cap_dt = tl.run_binary(
            "xtask", XTASK_BIN, bin_digest, ["spec-bundle", "verify", d_reb, "--json"], sandbox
        )
        rebind_refused = pr.returncode == 1 and parse_json(pr.stdout).get("transcript_custody_ok") is False

    writer.emit(
        step="transcript.capture.verify",
        gate=GATE_ID,
        inputs={"bin:xtask": bin_digest, "bundle": bundle_digest, "p03": p03_out_digest},
        expected={"t": "bool", "v": True, "src": "spec:BD-243"},
        observed={"t": "bool", "v": rebind_refused},
        cmp_op="eq",
        verdict="PASS" if rebind_refused else "FAIL",
        decision="refused" if rebind_refused else "missed",
        reason=None if rebind_refused else "unreviewed P-03 rebind was not refused",
        refusal=None,
        fault={
            "class": REBIND[1],
            "library": MUTATION_LIBRARY,
            "trial": 5,
            "control": REBIND[2] if rebind_refused else "missed",
        },
        exec_rec=cap_exec,
        elapsed_ms=cap_dt,
    )

    receipt = writer.finish_and_write(LOG_PATH)
    if receipt["verdict"] == "PASS" and tar_exists:
        final_receipt = os.path.join(sandbox, "receipt_with_log.json")
        fp, _, _ = tl.run_binary(
            "xtask",
            XTASK_BIN,
            bin_digest,
            [
                "spec-bundle",
                "verify",
                bundle_tar,
                "--log-digest",
                receipt["log_digest"],
                "--receipt-out",
                final_receipt,
                "--json",
            ],
            sandbox,
        )
        fj = parse_json(fp.stdout)
        if (
            fp.returncode != 0
            or fj.get("log_digest") != receipt["log_digest"]
            or not str(fj.get("receipt_digest", "")).startswith("blake3:")
        ):
            print("spec-bundle final receipt log_digest binding failed", file=sys.stderr)
            sys.exit(1)

print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    sys.exit(1)
