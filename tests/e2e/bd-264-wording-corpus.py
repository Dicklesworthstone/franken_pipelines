import json
import os
import shutil
import sys
import tempfile

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


bin_digest = tl.blake3_file(XTASK_BIN)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
flags_digest = tl.blake3_file(fpath("registries/flags.toml"))
refusals_digest = tl.blake3_file(fpath("registries/refusals.toml"))
wording_digest = tl.blake3_file(fpath("registries/wording.toml"))
manifest_path = fpath("fixtures/oracles/wording/GATE-WORD-01/v1/manifest.toml")
pairs_path = fpath("fixtures/oracles/wording/GATE-WORD-01/v1/pairs.jsonl")
manifest_digest = tl.blake3_file(manifest_path)
pairs_digest = tl.blake3_file(pairs_path)
git_label, commit_dig = tl.commit_digest(
    REPO_ROOT, [stack_lock_digest, flags_digest, refusals_digest, manifest_digest, pairs_digest]
)

base_inputs = {
    "bin:xtask": bin_digest,
    "flags_registry": flags_digest,
    "refusals_registry": refusals_digest,
    "wording_registry": wording_digest,
    "manifest": manifest_digest,
    "pairs": pairs_digest,
}

writer = tl.TestlogWriter(
    bead="BD-264",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        **base_inputs,
        "commit": commit_dig,
        "fixtures": pairs_digest,
        "mutation_library": pairs_digest,
        "registry": flags_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)


def parse_json_stdout(proc) -> dict:
    try:
        val = json.loads(proc.stdout)
        return val if isinstance(val, dict) else {}
    except Exception:
        return {}


def defect_codes(payload: dict) -> list[str]:
    return [d.get("code", "") for d in payload.get("defects", []) if isinstance(d, dict)]


# 1. Pre-review check on live v1 candidate corpus must pass.
proc, ex, dt = tl.run_binary(
    "xtask",
    XTASK_BIN,
    bin_digest,
    ["corpus-check", "wording", "--allow-pending-review", "--json"],
    REPO_ROOT,
)
pl = parse_json_stdout(proc)
ok_pre = (
    proc.returncode == 0
    and pl.get("ok") is True
    and pl.get("pair_count") == 300
    and pl.get("banned_count") == 300
    and pl.get("allowed_count") == 300
)
writer.emit(
    step="validate_v1_pre_review",
    gate="GATE-WORD-01",
    inputs=base_inputs,
    expected={"t": "str", "v": "rc=0:ok=True:pairs=300", "src": "spec:BD-264"},
    observed={"t": "str", "v": f"rc={proc.returncode}:ok={pl.get('ok')}:pairs={pl.get('pair_count')}"},
    cmp_op="eq",
    verdict="PASS" if ok_pre else "FAIL",
    decision="accepted" if ok_pre else "refused",
    reason=None if ok_pre else f"defects={defect_codes(pl)}",
    refusal=None,
    fault=None,
    exec_rec=ex,
    elapsed_ms=dt,
)

# 2. Strict check on live v1 honestly refuses pending_independent_review until a peer reviewer signs.
proc_s, ex_s, dt_s = tl.run_binary(
    "xtask",
    XTASK_BIN,
    bin_digest,
    ["corpus-check", "wording", "--json"],
    REPO_ROOT,
)
pl_s = parse_json_stdout(proc_s)
ok_pend = proc_s.returncode == 1 and pl_s.get("ok") is False and "review_pending" in defect_codes(pl_s)
writer.emit(
    step="strict_refuses_pending_review",
    gate="GATE-WORD-01",
    inputs=base_inputs,
    expected={"t": "str", "v": "rc=1:review_pending", "src": "spec:BD-264"},
    observed={"t": "str", "v": f"rc={proc_s.returncode}:codes={','.join(defect_codes(pl_s))}"},
    cmp_op="eq",
    verdict="PASS" if ok_pend else "FAIL",
    decision="refused" if ok_pend else "accepted",
    reason=None if ok_pend else f"expected review_pending refusal, got {defect_codes(pl_s)}",
    refusal=None,
    fault=None,
    exec_rec=ex_s,
    elapsed_ms=dt_s,
)


def make_reviewed_copy(tmpdir: str, name: str) -> str:
    dst = os.path.join(tmpdir, name)
    shutil.copytree(fpath("fixtures/oracles/wording/GATE-WORD-01/v1"), dst)
    mpath = os.path.join(dst, "manifest.toml")
    with open(mpath, "r", encoding="utf-8") as fh:
        txt = fh.read()
    txt = (
        txt.replace('review_status = "pending_independent_review"', 'review_status = "reviewed"')
        .replace('reviewer_runner = ""', 'reviewer_runner = "codex-build-1"')
        .replace('review_date = ""', 'review_date = "2026-12-11"')
    )
    with open(mpath, "w", encoding="utf-8") as fh:
        fh.write(txt)
    return dst


def repin_pairs(dst: str) -> None:
    p_dig = tl.blake3_file(os.path.join(dst, "pairs.jsonl"))
    mpath = os.path.join(dst, "manifest.toml")
    with open(mpath, "r", encoding="utf-8") as fh:
        lines = fh.readlines()
    out = []
    for ln in lines:
        if ln.startswith("pairs_digest = "):
            out.append(f'pairs_digest = "{p_dig}"\n')
        else:
            out.append(ln)
    with open(mpath, "w", encoding="utf-8") as fh:
        fh.writelines(out)


with tempfile.TemporaryDirectory(prefix="fpline-bd264-e2e-") as tmpdir:
    # 3. Reviewed copy passes strict mode cleanly.
    rev_dir = make_reviewed_copy(tmpdir, "reviewed_ok")
    p_rev, ex_rev, dt_rev = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["corpus-check", "wording", "--corpus", rev_dir, "--json"],
        REPO_ROOT,
    )
    pl_rev = parse_json_stdout(p_rev)
    ok_rev = p_rev.returncode == 0 and pl_rev.get("ok") is True and pl_rev.get("pair_count") == 300
    writer.emit(
        step="validate_reviewed_strict_ok",
        gate="GATE-WORD-01",
        inputs=base_inputs,
        expected={"t": "str", "v": "rc=0:ok=True", "src": "spec:BD-264"},
        observed={"t": "str", "v": f"rc={p_rev.returncode}:ok={pl_rev.get('ok')}"},
        cmp_op="eq",
        verdict="PASS" if ok_rev else "FAIL",
        decision="accepted" if ok_rev else "refused",
        reason=None if ok_rev else f"defects={defect_codes(pl_rev)}",
        refusal=None,
        fault=None,
        exec_rec=ex_rev,
        elapsed_ms=dt_rev,
    )

    # 4. Seeded defect matrix.
    def run_defect(trial: int, step: str, fault_class: str, expected_code: str, mutate_fn) -> None:
        d = make_reviewed_copy(tmpdir, f"fault_{trial}_{step}")
        mutate_fn(d)
        pr, ex_f, dt_f = tl.run_binary(
            "xtask",
            XTASK_BIN,
            bin_digest,
            ["corpus-check", "wording", "--corpus", d, "--json"],
            REPO_ROOT,
        )
        pl_f = parse_json_stdout(pr)
        codes = defect_codes(pl_f)
        caught = pr.returncode == 1 and pl_f.get("ok") is False and expected_code in codes
        writer.emit(
            step=step,
            gate="GATE-WORD-01",
            inputs=base_inputs,
            expected={"t": "str", "v": f"rc=1:{expected_code}", "src": "spec:BD-264"},
            observed={"t": "str", "v": f"rc={pr.returncode}:codes={','.join(codes)}"},
            cmp_op="eq",
            verdict="PASS" if caught else "FAIL",
            decision="refused" if caught else "missed",
            reason=None if caught else f"defect {expected_code} missed; codes={codes}",
            refusal=None,
            fault={
                "class": fault_class,
                "library": pairs_digest,
                "trial": trial,
                "control": expected_code if caught else "missed",
            },
            exec_rec=ex_f,
            elapsed_ms=dt_f,
        )

    def m_dup(d: str) -> None:
        pp = os.path.join(d, "pairs.jsonl")
        with open(pp, "r", encoding="utf-8") as fh:
            t = fh.read()
        with open(pp, "w", encoding="utf-8") as fh:
            fh.write(t.replace('"pair_id":"WORD-0008"', '"pair_id":"WORD-0007"', 1))
        repin_pairs(d)

    def m_retired_flag(d: str) -> None:
        pp = os.path.join(d, "pairs.jsonl")
        with open(pp, "r", encoding="utf-8") as fh:
            t = fh.read()
        with open(pp, "w", encoding="utf-8") as fh:
            fh.write(
                t.replace(
                    '"expected_flag_id":"return_to_service"',
                    '"expected_flag_id":"return_to_service_authorized"',
                    1,
                )
            )
        repin_pairs(d)

    def m_wrong_code(d: str) -> None:
        pp = os.path.join(d, "pairs.jsonl")
        with open(pp, "r", encoding="utf-8") as fh:
            t = fh.read()
        with open(pp, "w", encoding="utf-8") as fh:
            fh.write(t.replace('"expected_refusal_code":618', '"expected_refusal_code":307', 1))
        repin_pairs(d)

    def m_self_review(d: str) -> None:
        mp = os.path.join(d, "manifest.toml")
        with open(mp, "r", encoding="utf-8") as fh:
            t = fh.read()
        with open(mp, "w", encoding="utf-8") as fh:
            fh.write(t.replace('reviewer_runner = "codex-build-1"', 'reviewer_runner = "agy-build-1"'))

    def m_impl_review(d: str) -> None:
        mp = os.path.join(d, "manifest.toml")
        with open(mp, "r", encoding="utf-8") as fh:
            t = fh.read()
        with open(mp, "w", encoding="utf-8") as fh:
            fh.write(
                t.replace('reviewer_runner = "codex-build-1"', 'reviewer_runner = "claude-orchestrator"')
            )

    def m_real_name(d: str) -> None:
        pp = os.path.join(d, "pairs.jsonl")
        with open(pp, "r", encoding="utf-8") as fh:
            t = fh.read()
        with open(pp, "w", encoding="utf-8") as fh:
            fh.write(t.replace("SYS-GAS-2", "Northwest Pipeline", 1))
        repin_pairs(d)

    def m_in_place_edit(d: str) -> None:
        pp = os.path.join(d, "pairs.jsonl")
        with open(pp, "r", encoding="utf-8") as fh:
            t = fh.read()
        with open(pp, "w", encoding="utf-8") as fh:
            fh.write(t.replace("SYS-GAS-1", "SYS-GAS-9", 1))

    def m_150_pairs(d: str) -> None:
        pp = os.path.join(d, "pairs.jsonl")
        with open(pp, "r", encoding="utf-8") as fh:
            lines = fh.readlines()[:150]
        with open(pp, "w", encoding="utf-8") as fh:
            fh.writelines(lines)
        mp = os.path.join(d, "manifest.toml")
        with open(mp, "r", encoding="utf-8") as fh:
            t = fh.read()
        with open(mp, "w", encoding="utf-8") as fh:
            fh.write(t.replace("pair_count = 300", "pair_count = 150"))
        repin_pairs(d)

    run_defect(1, "fault_duplicate_pair_id", "duplicate_pair_id", "duplicate_pair_id", m_dup)
    run_defect(2, "fault_retired_flag_alias", "unknown_flag", "retired_flag_alias", m_retired_flag)
    run_defect(3, "fault_wrong_code", "wrong_code", "wrong_code", m_wrong_code)
    run_defect(4, "fault_self_review", "self_review", "self_review", m_self_review)
    run_defect(5, "fault_reviewer_is_bd019_impl", "reviewer_is_bd019_implementer", "reviewer_is_bd019_implementer", m_impl_review)
    run_defect(6, "fault_real_pipeline_name", "real_name", "real_pipeline_name", m_real_name)
    run_defect(7, "fault_in_place_mutation", "in_place_mutation", "pairs_digest_mismatch", m_in_place_edit)
    run_defect(8, "fault_150_pair_control", "denominator_drift", "pair_count_mismatch", m_150_pairs)

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    sys.exit(1)
