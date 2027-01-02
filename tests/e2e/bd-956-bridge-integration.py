import json
import os
import subprocess
import sys
import time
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
deny_digest = tl.blake3_file(fpath("deny.toml"))
refusals_digest = tl.blake3_file(fpath("registries/refusals.toml"))
gates_digest = tl.blake3_file(fpath("registries/gates.toml"))
questions_digest = tl.blake3_file(fpath("registries/questions.toml"))
git_label, commit_dig = tl.commit_digest(
    REPO_ROOT, [stack_lock_digest, deny_digest, refusals_digest, gates_digest, questions_digest]
)

writer = tl.TestlogWriter(
    bead="BD-956",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "deny": deny_digest,
        "fixtures": questions_digest,
        "gates": gates_digest,
        "questions": questions_digest,
        "refusals": refusals_digest,
        "registry": refusals_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)


def run_py(args: list[str]) -> tuple[subprocess.CompletedProcess[str], int]:
    t0 = time.monotonic()
    proc = subprocess.run(
        [sys.executable, *args],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    return proc, max(1, int((time.monotonic() - t0) * 1000))


# 1. Verify plan_lint.py auto-selects TOML mode with 272 canonical codes and baseline parity.
lint_proc, lint_dt = run_py(
    [
        "planning/tools/plan_lint.py",
        "--require-lmeaning",
        "--require-reg-parity",
        "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
        "--quiet",
    ]
)
lint_summary = {}
try:
    lint_summary = json.loads(lint_proc.stdout).get("summary", {})
except Exception:
    lint_summary = {}
lint_ok = (
    lint_proc.returncode == 0
    and lint_summary.get("source_mode") == "toml"
    and lint_summary.get("canonical_codes") == 272
    and lint_summary.get("sec76_codes") == 272
    and lint_summary.get("warning_baseline_comparison", {}).get("matches_baseline") is True
)
writer.emit(
    step="registries.plan_lint_toml_parity",
    inputs={"refusals": refusals_digest, "gates": gates_digest},
    expected={"t": "str", "v": "toml:272:baseline_match", "src": "spec:BD-018"},
    observed={
        "t": "str",
        "v": f"{lint_summary.get('source_mode')}:{lint_summary.get('canonical_codes')}:{lint_summary.get('warning_baseline_comparison', {}).get('matches_baseline')}",
    },
    cmp_op="eq",
    verdict="PASS" if lint_ok else "FAIL",
    decision="accepted" if lint_ok else "refused",
    reason=None if lint_ok else f"plan_lint rc={lint_proc.returncode} stderr={lint_proc.stderr[:300]}",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=lint_dt,
)

# 2. Verify plan_render.py --self-test passes 100%.
rend_proc, rend_dt = run_py(["planning/tools/plan_render.py", "--self-test", "--json"])
rend_ok = rend_proc.returncode == 0
writer.emit(
    step="registries.plan_render_self_test",
    inputs={"refusals": refusals_digest, "gates": gates_digest},
    expected={"t": "int", "v": "0", "src": "spec:BD-018"},
    observed={"t": "int", "v": str(rend_proc.returncode)},
    cmp_op="eq",
    verdict="PASS" if rend_ok else "FAIL",
    decision="accepted" if rend_ok else "refused",
    reason=None if rend_ok else rend_proc.stderr[:300],
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=rend_dt,
)

# 3. Verify all 5 canonical BD-018 registries + questions.toml + obligations.toml + 6 automata TOMLs parse cleanly.
reg_paths = [
    "registries/refusals.toml",
    "registries/verbs.toml",
    "registries/ids.toml",
    "registries/flags.toml",
    "registries/gates.toml",
    "registries/questions.toml",
    "registries/obligations.toml",
    "registries/automata/posting.toml",
    "registries/automata/effect.toml",
    "registries/automata/harvest.toml",
    "registries/automata/episode.toml",
    "registries/automata/close.toml",
    "registries/automata/nomination.toml",
]
bad_regs = []
for rel in reg_paths:
    full = fpath(rel)
    if not os.path.isfile(full):
        bad_regs.append(f"missing:{rel}")
        continue
    try:
        with open(full, "rb") as fh:
            tomllib.load(fh)
    except Exception as exc:
        bad_regs.append(f"parse:{rel}:{exc}")
reg_ok = not bad_regs
writer.emit(
    step="registries.all_canonical_toml_parse",
    inputs={"refusals": refusals_digest, "questions": questions_digest},
    expected={"t": "int", "v": str(len(reg_paths)), "src": "spec:BD-951"},
    observed={"t": "int", "v": str(len(reg_paths) - len(bad_regs))},
    cmp_op="eq",
    verdict="PASS" if reg_ok else "FAIL",
    decision="accepted" if reg_ok else "refused",
    reason=None if reg_ok else "; ".join(bad_regs),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=1,
)

# 3b. Verify registries/sources.toml (BD-049 / GATE-DATA-01) parses cleanly and resolves every access_terms link.
sources_err = None
sources_count = 0
try:
    with open(fpath("registries/sources.toml"), "rb") as fh:
        sdoc = tomllib.load(fh)
    cards = sdoc.get("sources", [])
    terms = {t["id"]: t for t in sdoc.get("access_terms", [])}
    sources_count = len(cards)
    if sdoc.get("registry") != "source_schema" or sources_count < 15:
        sources_err = f"unexpected sources.toml shape (registry={sdoc.get('registry')}, count={sources_count})"
    else:
        for c in cards:
            tid = c.get("access_terms")
            if tid not in terms:
                sources_err = f"source `{c.get('source_key')}` references missing access_terms `{tid}`"
                break
except Exception as exc:
    sources_err = str(exc)

writer.emit(
    step="registries.sources_toml_catalog",
    inputs={"commit": commit_dig},
    expected={"t": "str", "v": "ok", "src": "spec:BD-049"},
    observed={"t": "str", "v": "ok" if sources_err is None else f"err:{sources_err}"},
    cmp_op="eq",
    verdict="PASS" if sources_err is None else "FAIL",
    decision="accepted" if sources_err is None else "refused",
    reason=sources_err,
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=1,
)

# 4. Verify deny.toml admits fsqlite + all 14 fsqlite-* sibling crates with ../../LICENSE hash 0x3e2e0c66.
with open(fpath("deny.toml"), "rb") as fh:
    deny_doc = tomllib.load(fh)
expected_fsql = {
    "fsqlite",
    "fsqlite-ast",
    "fsqlite-btree",
    "fsqlite-core",
    "fsqlite-error",
    "fsqlite-func",
    "fsqlite-mvcc",
    "fsqlite-observability",
    "fsqlite-pager",
    "fsqlite-parser",
    "fsqlite-planner",
    "fsqlite-types",
    "fsqlite-vdbe",
    "fsqlite-vfs",
    "fsqlite-wal",
}
exc_names = {e.get("crate") for e in deny_doc.get("licenses", {}).get("exceptions", [])}
clar_ok = {
    c.get("crate")
    for c in deny_doc.get("licenses", {}).get("clarify", [])
    if any(
        f.get("path") == "../../LICENSE" and f.get("hash") == 0x3E2E0C66
        for f in c.get("license-files", [])
    )
}
missing_fsql = sorted((expected_fsql - exc_names) | (expected_fsql - clar_ok))
deny_ok = not missing_fsql
writer.emit(
    step="policy.deny_toml_15_fsqlite_riders",
    inputs={"deny": deny_digest},
    expected={"t": "int", "v": "15", "src": "spec:BD-950"},
    observed={"t": "int", "v": str(15 - len(missing_fsql))},
    cmp_op="eq",
    verdict="PASS" if deny_ok else "FAIL",
    decision="accepted" if deny_ok else "refused",
    reason=None if deny_ok else f"missing fsqlite riders: {missing_fsql}",
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=1,
)

# 5. Verify live workspace xtask gates (contract, budgets, flags, names, claims, roster, lifts, layers).
for step_name, subcmd in [
    ("xtask.check_contract", ["check-contract", "--json"]),
    ("xtask.check_budgets", ["check-budgets", "--json"]),
    ("xtask.check_flags", ["check-flags", "--json"]),
    ("xtask.check_names", ["check-names", "--json"]),
    ("xtask.check_claims", ["check-claims", "--json"]),
    ("xtask.check_roster", ["check-roster", "--json"]),
    ("xtask.check_lifts", ["check-lifts", "--json"]),
    ("xtask.check_facts", ["check-facts", "--json"]),
    ("xtask.check_quotes", ["check-quotes", "--json"]),
    ("xtask.check_sources", ["check-sources", "--json"]),
    ("xtask.check_layers", ["check-layers", "--live", "--json"]),
]:
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, subcmd, REPO_ROOT)
    ok = proc.returncode == 0
    if not ok:
        print(f"FAIL {step_name}: rc={proc.returncode} stdout={proc.stdout[:500]} stderr={proc.stderr[:500]}", file=sys.stderr)
    writer.emit(
        step=step_name,
        inputs={"bin:xtask": bin_digest, "commit": commit_dig},
        expected={"t": "int", "v": "0", "src": "spec:BD-956"},
        observed={"t": "int", "v": str(proc.returncode)},
        cmp_op="eq",
        verdict="PASS" if ok else "FAIL",
        decision="accepted" if ok else "refused",
        reason=None if ok else f"rc={proc.returncode} out={proc.stdout[:240]} err={proc.stderr[:240]}",
        refusal=None,
        fault=None,
        exec_rec=exec_rec,
        elapsed_ms=dt,
    )

# 6. Verify BD-954 / §42.4 non-blank non-comment src LOC budgets for all modified/added bridge crates.
def count_non_test_src_loc(crate_dir: str) -> int:
    total = 0
    src_root = fpath(os.path.join(crate_dir, "src"))
    for root, _, files in os.walk(src_root):
        for fn in sorted(files):
            if not fn.endswith(".rs"):
                continue
            with open(os.path.join(root, fn), "r", encoding="utf-8") as fh:
                for line in fh:
                    s = line.strip()
                    if s == "#[cfg(test)]":
                        break
                    if s and not s.startswith("//"):
                        total += 1
    return total

loc_limits = {
    "crates/fpline-registry": 6000,
    "crates/fpline-projection": 6000,
    "crates/fpline-service": 12000,
    "crates/fpline-cli": 7000,
    "crates/fpline-automata": 5000,
}
# A budget the owner raised replaces the limit above; its row names the BUDGET-AMEND record.
with open(fpath("registries/budgets.toml"), "rb") as fh:
    budget_rows = tomllib.load(fh)["crate"]
for row in budget_rows:
    if row.get("budget_amend") and f"crates/{row['crate']}" in loc_limits:
        loc_limits[f"crates/{row['crate']}"] = round(row["kloc_target"] * 1000)
loc_breaches = []
loc_observed = {}
for cdir, lim in loc_limits.items():
    n = count_non_test_src_loc(cdir)
    loc_observed[cdir] = n
    if n > lim:
        loc_breaches.append(f"{cdir}={n}>{lim}")
loc_ok = not loc_breaches
writer.emit(
    step="scope.bridge_crate_loc_budgets",
    inputs={"commit": commit_dig},
    expected={"t": "int", "v": "0", "src": "spec:BD-954"},
    observed={"t": "int", "v": str(len(loc_breaches))},
    cmp_op="eq",
    verdict="PASS" if loc_ok else "FAIL",
    decision="accepted" if loc_ok else "refused",
    reason=None if loc_ok else "; ".join(loc_breaches),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=1,
)

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    with open(LOG_PATH, "r", encoding="utf-8") as fh:
        for line in fh:
            rec = json.loads(line)
            if rec.get("verdict") == "FAIL":
                print(f"FAIL_DETAIL {rec.get('step')}: {rec.get('reason')}", file=sys.stderr)
    sys.exit(1)
