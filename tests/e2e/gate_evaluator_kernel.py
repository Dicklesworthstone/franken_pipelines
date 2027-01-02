"""BD-397 E2E harness for the pure M0 production gate evaluator kernel (`fpline-registry::gate_eval`)."""

from collections import deque
import os
from pathlib import Path
import subprocess
import sys
import tomllib

import testlog_v1 as tl

BEAD = "BD-397"
BIN = "fpline-registry-test"
ROOT = Path(__file__).resolve().parents[2]
FORBIDDEN_PREFIXES = ("fpline-coupon", "fpline-lab")
FORBIDDEN_SUBSTRINGS = ("fixture", "oracle")

# Independent frozen truth-table fixture expectations (never derived by running the kernel).
TRUTH_TABLE = [
    ("eval.pass.pass", "pass.pass", "pass", "satisfied", "pass"),
    ("eval.pass.fail", "pass.fail", "pass", "unsatisfied", "superseded_by_failure"),
    ("eval.pass.not_run", "pass.not_run", "pass", "unsatisfied", "outcome_not_permitted"),
    ("eval.record.pass", "record.pass", "record", "satisfied", "record"),
    ("eval.record.fail_measured", "record.fail_measured", "record", "satisfied", "record"),
    ("eval.record.not_run_reasoned", "record.not_run_reasoned", "record", "satisfied", "record"),
    ("eval.record.missing_denom", "record.missing_denom", "record", "unsatisfied", "missing_measured_denominators"),
    ("eval.kill.pass", "kill.pass", "kill", "satisfied", "pass"),
    ("eval.kill.fallback", "kill.fallback", "kill", "satisfied", "kill_fallback"),
    ("eval.kill.fallback_missing", "kill.fallback_missing", "kill", "unsatisfied", "fallback_evidence_missing"),
    ("eval.cond.default", "cond.default", "cond:OPEN-001", "satisfied", "owner_default_fallback"),
    ("eval.cond.approved", "cond.approved", "cond:OPEN-001", "satisfied", "owner_approved_pass"),
    ("eval.cond.expired", "cond.expired", "cond:OPEN-001", "unsatisfied", "stale_closure"),
]

TWO_STAGE_CASES = [
    ("eval.gate_data_01.catalogue", "gate_data_01.catalogue", "pass", "satisfied", "pass", "gtr_data01_cat"),
    ("eval.gate_data_01.linkcheck.weekly", "gate_data_01.linkcheck.weekly", "record", "satisfied", "record", "gtr_data01_wk"),
]

OWNER_CASES = [
    ("eval.owner.default", "owner.default", "cond:OPEN-001", "satisfied", "owner_default_fallback"),
    ("eval.owner.approved", "owner.approved", "cond:OPEN-001", "satisfied", "owner_approved_pass"),
    ("eval.owner.expired", "owner.expired", "cond:OPEN-001", "unsatisfied", "stale_closure"),
]

META_CASES = [
    ("meta.permute", "meta.permute", {"requirement": "meta", "status": "equal", "detail": "permute"}),
    ("meta.narrower_sibling", "meta.narrower_sibling", {"requirement": "pass", "status": "satisfied", "detail": "pass"}),
    ("meta.invalidation", "meta.invalidation", {"requirement": "record", "status": "unsatisfied", "detail": "stale_prerequisite"}),
    ("meta.alias", "meta.alias", {"requirement": "record", "status": "canonical_equal", "detail": "KA-RB-04"}),
]

NEGATIVE_CASES = [
    ("negative.self_witness", "negative.self_witness", "self_witness"),
    ("negative.unrelated_subject", "negative.unrelated_subject", "unrelated_subject"),
    ("negative.forbidden_scope", "negative.forbidden_scope", "forbidden_scope"),
    ("negative.stale_closure", "negative.stale_closure", "stale_closure"),
    ("negative.invalid_log", "negative.invalid_log", "log_invalid:V-04"),
    ("negative.missing_stage", "negative.missing_stage", "missing_stage"),
]


def read_toml(path: Path) -> dict:
    return tomllib.loads(path.read_text(encoding="utf-8"))


def production_dependencies(manifest: dict) -> set[str]:
    """What a crate's own manifest links outside its tests: every table but `dev-dependencies`, optional ones too."""
    tables = [manifest, *manifest.get("target", {}).values()]
    return {
        spec.get("package", key) if isinstance(spec, dict) else key
        for table in tables
        for kind in ("dependencies", "build-dependencies")
        for key, spec in table.get(kind, {}).items()
    }


def production_closure(root: Path, root_crates: list[str]) -> tuple[list[str], list[str]]:
    """Compute the transitive production dependency closure.

    Cargo.lock also lists this workspace's dev-dependencies, so our own crates are read from their manifests.
    """
    deps_by_pkg: dict[str, set[str]] = {}
    for pkg in read_toml(root / "Cargo.lock")["package"]:
        edges = deps_by_pkg.setdefault(pkg["name"], set())
        for dep in pkg.get("dependencies", []):
            edges.add(dep.split()[0])
    for member in read_toml(root / "Cargo.toml")["workspace"]["members"]:
        manifest = read_toml(root / member / "Cargo.toml")
        name, linked = manifest["package"]["name"], production_dependencies(manifest)
        if not linked <= deps_by_pkg[name]:
            raise ValueError(f"Cargo.lock lacks {sorted(linked - deps_by_pkg[name])} of {name}")
        deps_by_pkg[name] = linked

    visited: set[str] = set()
    queue = deque(root_crates)
    while queue:
        curr = queue.popleft()
        if curr in visited:
            continue
        visited.add(curr)
        for nxt in sorted(deps_by_pkg.get(curr, ())):
            if nxt not in visited:
                queue.append(nxt)

    closure = sorted(visited)
    forbidden = [
        name for name in closure
        if name.startswith(FORBIDDEN_PREFIXES)
        or (name.startswith("fpline-") and any(sub in name for sub in FORBIDDEN_SUBSTRINGS))
    ]
    return closure, forbidden


def run_kernel_probe(binary: Path, bin_pin: str, case: str):
    env_key = "FPLINE_BD397_CASE"
    os.environ[env_key] = case
    try:
        result, record, elapsed = tl.run_binary(
            BIN,
            str(binary),
            bin_pin,
            ["bd397_kernel_probe", "--exact", "--ignored", "--nocapture"],
            str(ROOT),
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return None, None, str(exc), None, 0
    finally:
        os.environ.pop(env_key, None)

    record["env"][env_key] = case
    record["env"] = dict(sorted(record["env"].items()))
    _, marker, rest = result.stdout.partition("\nBD397\t")
    if not marker:
        return result.returncode, None, "missing BD397 probe frame", record, elapsed
    payload, end_marker, _ = rest.partition("\tEND")
    if not end_marker:
        return result.returncode, None, "unterminated BD397 probe frame", record, elapsed
    fields = payload.split("\t")
    if len(fields) == 6 and fields[0] == "OK":
        parsed = {
            "requirement": fields[1],
            "status": fields[2],
            "detail": fields[3],
            "selected": fields[4],
            "digest": fields[5],
        }
        return result.returncode, parsed, "", record, elapsed
    return result.returncode, None, payload, record, elapsed


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: gate_evaluator_kernel.py <probe-bin> <log-out>", file=sys.stderr)
        return 2

    binary, log_path = Path(sys.argv[1]), Path(sys.argv[2])
    bin_pin = tl.blake3_file(str(binary))
    cli_closure, cli_forbidden = production_closure(ROOT, ["fpline-cli", "fpline-registry"])
    ci_closure, ci_forbidden = production_closure(ROOT, ["xtask", "fpline-registry"])

    cli_manifest_dig = tl.blake3_bytes(tl.canonical_json({"roots": ["fpline-cli", "fpline-registry"], "closure": cli_closure}).encode("utf-8"))
    ci_manifest_dig = tl.blake3_bytes(tl.canonical_json({"roots": ["xtask", "fpline-registry"], "closure": ci_closure}).encode("utf-8"))
    fixture_bundle = {
        "truth_table": TRUTH_TABLE,
        "two_stage": TWO_STAGE_CASES,
        "owner": OWNER_CASES,
        "meta": META_CASES,
        "negative": NEGATIVE_CASES,
    }
    fixtures_dig = tl.blake3_bytes(tl.canonical_json(fixture_bundle).encode("utf-8"))
    fixture_src = f"fixture:{fixtures_dig.removeprefix('blake3:')}"

    pins = {
        f"bin:{BIN}": bin_pin,
        "fixtures": fixtures_dig,
        "mutation_library": fixtures_dig,
        "link_manifest:cli": cli_manifest_dig,
        "link_manifest:ci": ci_manifest_dig,
        "registry": tl.blake3_file(str(ROOT / "crates/fpline-registry/src/gate_eval.rs")),
        "stack_lock": tl.blake3_file(str(ROOT / "franken-stack.lock")),
    }
    label, pins["commit"] = tl.commit_digest(str(ROOT), list(pins.values()))
    writer = tl.TestlogWriter(
        BEAD,
        str(ROOT),
        __file__,
        binary.parent.parent.name if binary.parent.parent.name else "unknown",
        pins,
        label,
        replay_argv=["bash", str(ROOT / "tests/e2e/gate_evaluator_kernel.sh")],
    )

    per_class = {
        "pass": {"total": 0, "pass": 0, "fail": 0},
        "record": {"total": 0, "pass": 0, "fail": 0},
        "kill": {"total": 0, "pass": 0, "fail": 0},
        "cond": {"total": 0, "pass": 0, "fail": 0},
        "meta": {"total": 0, "pass": 0, "fail": 0},
        "negative": {"total": 0, "pass": 0, "fail": 0},
        "link": {"total": 0, "pass": 0, "fail": 0},
    }

    def bump(cls: str, ok: bool) -> None:
        per_class[cls]["total"] += 1
        per_class[cls]["pass" if ok else "fail"] += 1

    # 1. Truth table across all four acceptance classes (`pass`, `record`, `kill`, `cond:<OPEN-id>`).
    for step, case, exp_req, exp_status, exp_detail in TRUTH_TABLE:
        rc, parsed, err, rec, elapsed = run_kernel_probe(binary, bin_pin, case)
        expected = {"requirement": exp_req, "status": exp_status, "detail": exp_detail}
        observed = (
            {"requirement": parsed["requirement"], "status": parsed["status"], "detail": parsed["detail"]}
            if parsed is not None
            else {"exit": rc if rc is not None else -1, "error": err}
        )
        ok = rc == 0 and observed == expected
        cls = step.split(".")[1]
        bump(cls, ok)
        writer.emit(
            step=step,
            inputs=pins,
            expected=tl.capture_typed_value(expected) | {"src": fixture_src},
            observed=tl.capture_typed_value(observed),
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="accepted" if ok else "refused",
            reason=None if ok else f"BD-397 {step} mismatch ({err or observed})",
            refusal=None,
            fault=None,
            seed={"kind": "fixture", "value": case},
            exec_rec=rec,
            elapsed_ms=elapsed,
        )

    # 2. Golden two-stage GATE-DATA-01 (`catalogue` + `linkcheck.weekly`).
    for step, case, exp_req, exp_status, exp_detail, exp_sel in TWO_STAGE_CASES:
        rc, parsed, err, rec, elapsed = run_kernel_probe(binary, bin_pin, case)
        expected = {"requirement": exp_req, "status": exp_status, "detail": exp_detail, "selected": exp_sel}
        observed = (
            {
                "requirement": parsed["requirement"],
                "status": parsed["status"],
                "detail": parsed["detail"],
                "selected": parsed["selected"],
            }
            if parsed is not None
            else {"exit": rc if rc is not None else -1, "error": err}
        )
        ok = rc == 0 and observed == expected
        bump("pass" if exp_req == "pass" else "record", ok)
        writer.emit(
            step=step,
            inputs=pins,
            expected=tl.capture_typed_value(expected) | {"src": fixture_src},
            observed=tl.capture_typed_value(observed),
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="accepted" if ok else "refused",
            reason=None if ok else f"BD-397 {step} mismatch ({err or observed})",
            refusal=None,
            fault=None,
            seed={"kind": "fixture", "value": case},
            exec_rec=rec,
            elapsed_ms=elapsed,
        )

    # 3. Owner-gated cond:<OPEN-001> cases (`default`, `approved`, `expired`).
    for step, case, exp_req, exp_status, exp_detail in OWNER_CASES:
        rc, parsed, err, rec, elapsed = run_kernel_probe(binary, bin_pin, case)
        expected = {"requirement": exp_req, "status": exp_status, "detail": exp_detail}
        observed = (
            {"requirement": parsed["requirement"], "status": parsed["status"], "detail": parsed["detail"]}
            if parsed is not None
            else {"exit": rc if rc is not None else -1, "error": err}
        )
        ok = rc == 0 and observed == expected
        bump("cond", ok)
        writer.emit(
            step=step,
            inputs=pins,
            expected=tl.capture_typed_value(expected) | {"src": fixture_src},
            observed=tl.capture_typed_value(observed),
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="accepted" if ok else "refused",
            reason=None if ok else f"BD-397 {step} mismatch ({err or observed})",
            refusal=None,
            fault=None,
            seed={"kind": "fixture", "value": case},
            exec_rec=rec,
            elapsed_ms=elapsed,
        )

    # 4. Metamorphic invariants (`permute`, `narrower_sibling`, `invalidation`, `alias`).
    for step, case, expected in META_CASES:
        rc, parsed, err, rec, elapsed = run_kernel_probe(binary, bin_pin, case)
        observed = (
            {"requirement": parsed["requirement"], "status": parsed["status"], "detail": parsed["detail"]}
            if parsed is not None
            else {"exit": rc if rc is not None else -1, "error": err}
        )
        ok = rc == 0 and observed == expected
        bump("meta", ok)
        writer.emit(
            step=step,
            inputs=pins,
            expected=tl.capture_typed_value(expected) | {"src": fixture_src},
            observed=tl.capture_typed_value(observed),
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="accepted" if ok else "refused",
            reason=None if ok else f"BD-397 {step} mismatch ({err or observed})",
            refusal=None,
            fault=None,
            seed={"kind": "fixture", "value": case},
            exec_rec=rec,
            elapsed_ms=elapsed,
        )

    # 5. Negative controls (self-witness, unrelated subject, forbidden scope, stale closure, invalid log, missing stage).
    for trial_idx, (step, case, exp_missing) in enumerate(NEGATIVE_CASES):
        rc, parsed, err, rec, elapsed = run_kernel_probe(binary, bin_pin, case)
        expected = {"status": "unsatisfied", "missing_reason": exp_missing}
        observed = (
            {"status": parsed["status"], "missing_reason": parsed["detail"]}
            if parsed is not None
            else {"exit": rc if rc is not None else -1, "error": err}
        )
        ok = rc == 0 and observed == expected
        bump("negative", ok)
        writer.emit(
            step=step,
            inputs=pins,
            expected=tl.capture_typed_value(expected) | {"src": fixture_src},
            observed=tl.capture_typed_value(observed),
            cmp_op="eq",
            verdict="PASS" if ok else "FAIL",
            decision="caught" if ok else "missed",
            reason=None if ok else f"BD-397 {step} negative control missed ({err or observed})",
            refusal=None,
            seed={"kind": "fixture", "value": case},
            fault={
                "class": case.removeprefix("negative."),
                "library": fixtures_dig,
                "trial": trial_idx,
                "control": exp_missing if ok else "missed",
            },
            exec_rec=rec,
            elapsed_ms=elapsed,
        )

    # 6. Link-boundary verification for CLI and CI production closures (`[]`, `cmp set_eq`).
    for target, forbidden in (("cli", cli_forbidden), ("ci", ci_forbidden)):
        ok = len(forbidden) == 0
        bump("link", ok)
        writer.emit(
            step=f"link.boundary.{target}",
            inputs=pins,
            expected={"t": "list", "v": [], "src": f"spec:{BEAD}"},
            observed={"t": "list", "v": [{"t": "str", "v": item} for item in forbidden]},
            cmp_op="set_eq",
            verdict="PASS" if ok else "FAIL",
            decision="accepted" if ok else "refused",
            reason=None if ok else f"forbidden production crates linked into {target}: {forbidden}",
            refusal=None,
            fault=None,
            exec_rec=None,
            elapsed_ms=0.0,
            seed={"kind": "fixture", "value": f"link-boundary-{target}"},
        )

    log_path.parent.mkdir(parents=True, exist_ok=True)
    summary = writer.finish_and_write(str(log_path))
    summary["per_class_counts"] = per_class
    summary["link_boundaries"] = {
        "cli_closure_count": len(cli_closure),
        "cli_forbidden": cli_forbidden,
        "ci_closure_count": len(ci_closure),
        "ci_forbidden": ci_forbidden,
    }
    print(tl.canonical_json(summary))
    return int(summary["verdict"] != "PASS")


if __name__ == "__main__":
    raise SystemExit(main())
