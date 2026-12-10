import json
import os
import sys
import tempfile
import tomllib

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


bin_digest = tl.blake3_file(XTASK_BIN)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
reg_path = fpath("registries/reg_citations.toml")
reg_digest = tl.blake3_file(reg_path)
plan_path = fpath("COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md")
plan_digest = tl.blake3_file(plan_path)
git_label, commit_dig = tl.commit_digest(REPO_ROOT, [stack_lock_digest, reg_digest, plan_digest])

writer = tl.TestlogWriter(
    bead="BD-066",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": reg_digest,
        "mutation_library": reg_digest,
        "plan": plan_digest,
        "reg_citations": reg_digest,
        "registry": reg_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

# 1. load_registry
with open(reg_path, "rb") as fh:
    reg_doc = tomllib.load(fh)
pins = reg_doc.get("part_pin", [])
citations = reg_doc.get("citation", [])
load_ok = (
    reg_doc.get("registry") == "reg_citations"
    and reg_doc.get("canonicalization_id") == "ws-collapse-v1"
    and len(pins) >= 4
    and len(citations) >= 12
)
writer.emit(
    step="load_registry",
    inputs={"reg_citations": reg_digest},
    expected={"t": "str", "v": "reg_citations:ws-collapse-v1", "src": "spec:BD-066"},
    observed={
        "t": "str",
        "v": f"{reg_doc.get('registry')}:{reg_doc.get('canonicalization_id')}",
    },
    cmp_op="eq",
    verdict="PASS" if load_ok else "FAIL",
    decision="accepted" if load_ok else "refused",
    reason=None if load_ok else f"pins={len(pins)} citations={len(citations)}",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=1,
)

# 2. collect_plan_quotes: verify the plan names key M0 regulatory citations tracked in reg_citations.toml.
with open(plan_path, "r", encoding="utf-8") as fh:
    plan_text = fh.read()
required_plan_markers = [
    "284.12(b)(1)(i)(B)",
    "284.13(d)(1)",
    "342.3(c)",
    "192.105",
    "192.712(f)",
    "192.933(b)",
    "PHMSA-2025-0019",
]
missing_markers = [m for m in required_plan_markers if m not in plan_text]
plan_ok = not missing_markers
writer.emit(
    step="collect_plan_quotes",
    inputs={"plan": plan_digest, "reg_citations": reg_digest},
    expected={"t": "int", "v": str(len(required_plan_markers)), "src": "spec:BD-066"},
    observed={"t": "int", "v": str(len(required_plan_markers) - len(missing_markers))},
    cmp_op="eq",
    verdict="PASS" if plan_ok else "FAIL",
    decision="accepted" if plan_ok else "refused",
    reason=None if plan_ok else f"missing plan markers: {missing_markers}",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=1,
)

# 3. check_quotes (per quote via real xtask check-quotes --json, logging canonicalization_id & raw_exact diagnostic)
cq_proc, cq_exec, cq_dt = tl.run_binary(
    "xtask", XTASK_BIN, bin_digest, ["check-quotes", "--json"], REPO_ROOT
)
cq_payload = {}
try:
    cq_payload = json.loads(cq_proc.stdout)
except Exception:
    cq_payload = {}
cq_records = cq_payload.get("records", [])
cq_ok = (
    cq_proc.returncode == 0
    and cq_payload.get("ok") is True
    and cq_payload.get("canonicalization_id") == "ws-collapse-v1"
    and len(cq_records) == len(citations)
)
writer.emit(
    step="check_quotes",
    inputs={"bin:xtask": bin_digest, "reg_citations": reg_digest},
    expected={"t": "int", "v": str(len(citations)), "src": "spec:BD-066"},
    observed={"t": "int", "v": str(len(cq_records)) if cq_ok else "-1"},
    cmp_op="eq",
    verdict="PASS" if cq_ok else "FAIL",
    decision="accepted" if cq_ok else "refused",
    reason=None if cq_ok else f"rc={cq_proc.returncode} err={cq_proc.stderr[:240]}",
    refusal=None,
    fault=None,
    exec_rec=cq_exec,
    elapsed_ms=cq_dt,
)

# Emit one BD-042 record per verified citation row naming cite, edition, span_sha256,
# canonicalization_id, governing verdict, and independent raw_exact diagnostic.
for rec in cq_records:
    rec_ok = (
        rec.get("canonicalization_id") == "ws-collapse-v1"
        and rec.get("governing_match") is True
        and isinstance(rec.get("raw_exact_match"), bool)
        and isinstance(rec.get("span_sha256"), str)
        and rec["span_sha256"].startswith("sha256:")
    )
    writer.emit(
        step=f"check_quotes.{rec.get('id', 'unknown')}",
        inputs={"reg_citations": reg_digest},
        expected={"t": "str", "v": "ws-collapse-v1:PASS", "src": "spec:GATE-REG-01"},
        observed={
            "t": "map",
            "v": {
                "cite": {"t": "str", "v": str(rec.get("cite", ""))},
                "edition": {"t": "str", "v": str(rec.get("edition", ""))},
                "span_sha256": {"t": "str", "v": str(rec.get("span_sha256", ""))},
                "canonicalization_id": {"t": "str", "v": str(rec.get("canonicalization_id", ""))},
                "governing_verdict": {"t": "str", "v": str(rec.get("verdict", "FAIL"))},
                "raw_exact_diagnostic": {"t": "bool", "v": bool(rec.get("raw_exact_match", False))},
            },
        },
        cmp_op="eq",
        verdict="PASS" if rec_ok else "FAIL",
        decision="accepted" if rec_ok else "refused",
        reason=rec.get("error"),
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=1,
    )

# 4. reg_show_asof: historical 2025-07-01 and current 2026-11-25 replay.
hist_proc, hist_exec, hist_dt = tl.run_binary(
    "xtask",
    XTASK_BIN,
    bin_digest,
    ["check-quotes", "--show", "18 CFR 342.3", "--as-of", "2025-07-01", "--json"],
    REPO_ROOT,
)
curr_proc, curr_exec, curr_dt = tl.run_binary(
    "xtask",
    XTASK_BIN,
    bin_digest,
    ["check-quotes", "--show", "18 CFR 342.3", "--as-of", "2026-11-25", "--json"],
    REPO_ROOT,
)
hist_json = {}
curr_json = {}
try:
    hist_json = json.loads(hist_proc.stdout)
except Exception:
    pass
try:
    curr_json = json.loads(curr_proc.stdout)
except Exception:
    pass
show_ok = (
    hist_proc.returncode == 0
    and curr_proc.returncode == 0
    and hist_json.get("edition") == "2025-07-01"
    and curr_json.get("edition") == "2026-11-25"
    and hist_json.get("source_sha256") != curr_json.get("source_sha256")
)
writer.emit(
    step="reg_show_asof",
    inputs={"bin:xtask": bin_digest, "reg_citations": reg_digest},
    expected={"t": "str", "v": "2025-07-01->2026-11-25", "src": "spec:BD-066"},
    observed={
        "t": "str",
        "v": f"{hist_json.get('edition')}->{curr_json.get('edition')}",
    },
    cmp_op="eq",
    verdict="PASS" if show_ok else "FAIL",
    decision="accepted" if show_ok else "refused",
    reason=None if show_ok else f"hist_rc={hist_proc.returncode} curr_rc={curr_proc.returncode}",
    refusal=None,
    fault=None,
    exec_rec=hist_exec,
    elapsed_ms=hist_dt + curr_dt,
)

# 5. reg_diff: 2025-07-01 vs 2026-11-25 edition pair.
diff_proc, diff_exec, diff_dt = tl.run_binary(
    "xtask",
    XTASK_BIN,
    bin_digest,
    [
        "check-quotes",
        "--diff",
        "18 CFR 342.3",
        "--from",
        "2025-07-01",
        "--to",
        "2026-11-25",
        "--json",
    ],
    REPO_ROOT,
)
diff_json = {}
try:
    diff_json = json.loads(diff_proc.stdout)
except Exception:
    pass
diff_ok = (
    diff_proc.returncode == 0
    and diff_json.get("ok") is True
    and diff_json.get("changed_count") == 1
    and diff_json.get("from_edition") == "2025-07-01"
    and diff_json.get("to_edition") == "2026-11-25"
)
writer.emit(
    step="reg_diff",
    inputs={"bin:xtask": bin_digest, "reg_citations": reg_digest},
    expected={"t": "int", "v": "1", "src": "spec:BD-066"},
    observed={"t": "int", "v": str(diff_json.get("changed_count", -1))},
    cmp_op="eq",
    verdict="PASS" if diff_ok else "FAIL",
    decision="accepted" if diff_ok else "refused",
    reason=None if diff_ok else f"rc={diff_proc.returncode} out={diff_proc.stdout[:200]}",
    refusal=None,
    fault=None,
    exec_rec=diff_exec,
    elapsed_ms=diff_dt,
)

# 6. decision_edition_check: expects FPLINE-REF-206 (Stale, exit 3) on obsolete 2025-07-01 edition at 2026-08-01.
dec_proc, dec_exec, dec_dt = tl.run_binary(
    "xtask",
    XTASK_BIN,
    bin_digest,
    [
        "check-quotes",
        "--check-decision",
        "18 CFR 342.3",
        "--edition",
        "2025-07-01",
        "--effective",
        "2026-08-01",
        "--compliance",
        "2026-08-01",
        "--json",
    ],
    REPO_ROOT,
)
dec_json = {}
try:
    dec_json = json.loads(dec_proc.stdout)
except Exception:
    pass
dec_ok = dec_proc.returncode == 3 and dec_json.get("refusal_code") == "FPLINE-REF-206"
writer.emit(
    step="decision_edition_check",
    inputs={"bin:xtask": bin_digest, "reg_citations": reg_digest},
    expected={"t": "str", "v": "FPLINE-REF-206", "src": "spec:BD-066"},
    observed={"t": "str", "v": str(dec_json.get("refusal_code", f"rc={dec_proc.returncode}"))},
    cmp_op="eq",
    verdict="PASS" if dec_ok else "FAIL",
    decision="refused",
    reason=None if dec_ok else f"rc={dec_proc.returncode} out={dec_proc.stdout[:200]}",
    refusal={"code": "FPLINE-REF-206", "title": "Stale"} if dec_ok else None,
    fault=None,
    exec_rec=dec_exec,
    elapsed_ms=dec_dt,
)

# 7. Fault steps: fault_one_word and fault_missing_edition (both MUST fail xtask check-quotes).
with open(reg_path, "r", encoding="utf-8") as fh:
    orig_reg_text = fh.read()

with tempfile.TemporaryDirectory(prefix="fpline-bd066-fault-") as tmpdir:
    one_word_path = os.path.join(tmpdir, "one_word.toml")
    mutated_word = orig_reg_text.replace(
        "takes effect subject to refund.",
        "takes effect subject to review.",
        1,
    )
    with open(one_word_path, "w", encoding="utf-8") as fh:
        fh.write(mutated_word)

    fw_proc, fw_exec, fw_dt = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["check-quotes", "--root", REPO_ROOT, "--registry", one_word_path, "--json"],
        REPO_ROOT,
    )
    fw_json = {}
    try:
        fw_json = json.loads(fw_proc.stdout)
    except Exception:
        pass
    fw_ok = fw_proc.returncode == 1 and fw_json.get("ok") is False and fw_json.get("failure_count", 0) >= 1
    writer.emit(
        step="fault_one_word",
        inputs={"bin:xtask": bin_digest, "reg_citations": reg_digest},
        expected={"t": "str", "v": "rc=1:ok=False", "src": "spec:BD-066"},
        observed={"t": "str", "v": f"rc={fw_proc.returncode}:ok={fw_json.get('ok')}"},
        cmp_op="eq",
        verdict="PASS" if fw_ok else "FAIL",
        decision="refused" if fw_ok else "missed",
        reason=None if fw_ok else f"unexpected one-word result rc={fw_proc.returncode}",
        refusal=None,
        fault={"class": "quote_drift", "library": reg_digest, "trial": 1, "control": "GATE-REG-01" if fw_ok else "missed"},
        exec_rec=fw_exec,
        elapsed_ms=fw_dt,
    )

    miss_ed_path = os.path.join(tmpdir, "missing_edition.toml")
    mutated_ed = orig_reg_text.replace(
        'id = "rc_18cfr_342_3_a"\ncite = "18 CFR 342.3(a)"\ntitle = 18\npart = "342"\nsection = "342.3"\nparagraph = "(a)"\nedition = "2026-11-25"',
        'id = "rc_18cfr_342_3_a"\ncite = "18 CFR 342.3(a)"\ntitle = 18\npart = "342"\nsection = "342.3"\nparagraph = "(a)"\nedition = ""',
        1,
    )
    with open(miss_ed_path, "w", encoding="utf-8") as fh:
        fh.write(mutated_ed)

    fe_proc, fe_exec, fe_dt = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["check-quotes", "--root", REPO_ROOT, "--registry", miss_ed_path, "--json"],
        REPO_ROOT,
    )
    fe_json = {}
    try:
        fe_json = json.loads(fe_proc.stdout)
    except Exception:
        pass
    fe_ok = fe_proc.returncode == 1 and fe_json.get("ok") is False and fe_json.get("failure_count", 0) >= 1
    writer.emit(
        step="fault_missing_edition",
        inputs={"bin:xtask": bin_digest, "reg_citations": reg_digest},
        expected={"t": "str", "v": "rc=1:ok=False", "src": "spec:BD-066"},
        observed={"t": "str", "v": f"rc={fe_proc.returncode}:ok={fe_json.get('ok')}"},
        cmp_op="eq",
        verdict="PASS" if fe_ok else "FAIL",
        decision="refused" if fe_ok else "missed",
        reason=None if fe_ok else f"unexpected missing-edition result rc={fe_proc.returncode}",
        refusal=None,
        fault={"class": "missing_edition", "library": reg_digest, "trial": 2, "control": "GATE-REG-01" if fe_ok else "missed"},
        exec_rec=fe_exec,
        elapsed_ms=fe_dt,
    )

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    sys.exit(1)
