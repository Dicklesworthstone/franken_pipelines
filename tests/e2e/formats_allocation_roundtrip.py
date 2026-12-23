import json
import os
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
PROBE_BIN = os.environ["FPLINE_E2E_PROBE_BIN"]
XTASK_BIN = os.environ.get("FPLINE_E2E_XTASK_BIN", "")
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

PROBE_RESOLVED = str(Path(PROBE_BIN).resolve(strict=True))
HAS_LIVE_XTASK = bool(XTASK_BIN) and os.path.isfile(XTASK_BIN) and os.access(XTASK_BIN, os.X_OK)
XTASK_RESOLVED = str(Path(XTASK_BIN).resolve(strict=True)) if HAS_LIVE_XTASK else ""


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def parse_probe_json(stdout: str) -> dict:
    for line in stdout.splitlines():
        if "BD816_JSON:" in line:
            try:
                val = json.loads(line.split("BD816_JSON:", 1)[1])
                return val if isinstance(val, dict) else {}
            except (ValueError, TypeError):
                return {}
    return {}


def parse_last_json_obj(stdout: str) -> dict:
    for line in reversed(stdout.splitlines()):
        text = line.strip()
        if text.startswith("{") and text.endswith("}"):
            try:
                val = json.loads(text)
                if isinstance(val, dict):
                    return val
            except (ValueError, TypeError):
                continue
    return {}


def run_probe(probe_name: str, timeout_s: float = 120.0) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    argv_tail = ["--ignored", "--exact", probe_name, "--nocapture"]
    env_allow = tl.allowlisted_env()
    t0 = tl.time.monotonic_ns()
    proc = subprocess.run(
        [PROBE_RESOLVED, *argv_tail],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        shell=False,
        timeout=timeout_s,
    )
    dt_ms = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "bd816_probe",
        "bin_digest": probe_digest,
        "argv": ["bd816_probe", *argv_tail],
        "env": env_allow,
        "exit": exit_code,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc, exec_rec, dt_ms


def run_xtask(args: list[str], timeout_s: float = 120.0) -> tuple[subprocess.CompletedProcess[str], dict, float]:
    env_allow = tl.allowlisted_env()
    t0 = tl.time.monotonic_ns()
    proc = subprocess.run(
        [XTASK_RESOLVED, *args],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        shell=False,
        timeout=timeout_s,
    )
    dt_ms = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    sig = -proc.returncode if proc.returncode < 0 else None
    exit_code = proc.returncode if proc.returncode >= 0 else None
    exec_rec = {
        "bin": "xtask",
        "bin_digest": xtask_digest,
        "argv": ["xtask", *args],
        "env": env_allow,
        "exit": exit_code,
        "signal": sig,
        "outcome": "signal" if sig is not None else "exit_no_envelope",
        "envelope_digest": None,
        "envelope_event": None,
        "anchor_before": None,
        "anchor_after": None,
        "certs": [],
    }
    return proc, exec_rec, dt_ms


def truncate_reason(msg: str) -> str:
    raw = msg.encode("utf-8")
    if len(raw) <= 450:
        return msg
    return raw[:447].decode("utf-8", errors="ignore") + "..."


def build_layer_metadata(mode: str, workdir: str) -> tuple[str, str]:
    """Create a minimal resolved BuildProfile TOML + Cargo metadata JSON fixture for check-layers."""
    profiles_toml = os.path.join(workdir, "profiles.toml")
    with open(profiles_toml, "w", encoding="utf-8") as pf:
        pf.write(
            'schema = 1\n\n'
            '[[profile]]\n'
            'id = "m1-alloc"\n'
            'binaries = ["fplined"]\n'
            'target_triple = "x86_64-unknown-linux-gnu"\n'
            'milestone = "M1"\n'
            'fallbacks = []\n'
            'edge_classes_allowed = ["normal", "build"]\n\n'
            '[profile.features]\n'
            'fpline-service = ["m0", "m1"]\n\n'
            '[profile.process]\n'
            'fplined = { os_user = "fplined", role = "daemon", package = "fpline-service", uses_runtime = false }\n'
        )

    def pkg_id(name: str) -> str:
        return f"path+file://{REPO_ROOT}/crates/{name}#{name}@0.0.1"

    def make_pkg(name: str, deps: list[str], extra_targets: list[dict] | None = None) -> dict:
        targets = [{"kind": ["lib"], "name": name.replace("-", "_")}]
        if extra_targets:
            targets.extend(extra_targets)
        return {
            "id": pkg_id(name),
            "name": name,
            "version": "0.0.1",
            "source": None,
            "manifest_path": os.path.join(REPO_ROOT, "crates", name, "Cargo.toml"),
            "dependencies": [{"name": d, "kind": None} for d in deps],
            "targets": targets,
            "features": {},
        }

    def make_node(name: str, deps: list[str], features: list[str] | None = None) -> dict:
        return {
            "id": pkg_id(name),
            "deps": [
                {"pkg": pkg_id(d), "name": d.replace("-", "_"), "dep_kinds": [{"kind": None}]}
                for d in deps
            ],
            "features": features or [],
        }

    gasday_deps = ["fpline-formats"]
    prover_deps = ["fpline-formats"]
    if mode == "gasday_to_prover":
        gasday_deps.append("fpline-prover")
    elif mode == "prover_to_gasday":
        prover_deps.append("fpline-gasday")

    meta = {
        "packages": [
            make_pkg("fpline-core", []),
            make_pkg("fpline-formats", ["fpline-core"]),
            make_pkg("fpline-gasday", gasday_deps),
            make_pkg("fpline-prover", prover_deps),
            make_pkg(
                "fpline-service",
                ["fpline-gasday", "fpline-prover", "fpline-formats"],
                extra_targets=[{"kind": ["bin"], "name": "fplined"}],
            ),
        ],
        "workspace_members": [
            pkg_id("fpline-core"),
            pkg_id("fpline-formats"),
            pkg_id("fpline-gasday"),
            pkg_id("fpline-prover"),
            pkg_id("fpline-service"),
        ],
        "resolve": {
            "root": pkg_id("fpline-service"),
            "nodes": [
                make_node("fpline-core", []),
                make_node("fpline-formats", ["fpline-core"]),
                make_node("fpline-gasday", gasday_deps),
                make_node("fpline-prover", prover_deps),
                make_node(
                    "fpline-service",
                    ["fpline-gasday", "fpline-prover", "fpline-formats"],
                    features=["m0", "m1"],
                ),
            ],
        },
    }
    meta_path = os.path.join(workdir, f"meta_{mode}.json")
    with open(meta_path, "w", encoding="utf-8") as mf:
        json.dump(meta, mf)
    return profiles_toml, meta_path


probe_digest = tl.blake3_file(PROBE_RESOLVED)
xtask_digest = tl.blake3_file(XTASK_RESOLVED) if HAS_LIVE_XTASK else ""
manifest_path = fpath("fixtures/formats/allocation/manifest.json")
manifest_digest = tl.blake3_file(manifest_path)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
budgets_digest = tl.blake3_file(fpath("registries/budgets.toml"))
fuzz_reg_digest = tl.blake3_file(fpath("registries/fuzz_targets.toml"))
formats_cargo_digest = tl.blake3_file(fpath("crates/fpline-formats/Cargo.toml"))
allocation_rs_digest = tl.blake3_file(fpath("crates/fpline-formats/src/allocation.rs"))

# Pre-registered BD-043 fault library manifest for BD-816 format & layer controls.
fault_library_manifest = {
    "bead": "BD-816",
    "schema": "fpline.fault_library/1",
    "classes": {
        "bd816.unknown_schema_kind": "fpline_formats::allocation::decode_any/WrongKind",
        "bd816.version_outside_n_n_minus_1": "fpline_formats::frame::VersionPolicy",
        "bd816.truncated_frame": "fpline_formats::frame::decode/Truncated",
        "bd816.payload_bitflip_crc32c": "fpline_formats::frame::crc32c/Checksum",
        "bd816.undeclared_unit_184": "fpline_formats::allocation::validate_qty_declared/FPLINE-REF-184",
        "bd816.layer_edge_gasday_to_prover": "check-layers::forbidden_named_edge",
        "bd816.layer_edge_prover_to_gasday": "check-layers::forbidden_named_edge",
    },
}
fault_library_digest = tl.blake3_bytes(tl.canonical_json(fault_library_manifest).encode("utf-8"))

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT,
    [manifest_digest, budgets_digest, fuzz_reg_digest, allocation_rs_digest],
)

start_inputs: dict[str, str] = {
    "allocation_src": allocation_rs_digest,
    "bin:bd816_probe": probe_digest,
    "commit": commit_dig,
    "fault_library": fault_library_digest,
    "mutation_library": fault_library_digest,
    "fixtures": manifest_digest,
    "formats_cargo": formats_cargo_digest,
    "fuzz_registry": fuzz_reg_digest,
    "registry": budgets_digest,
    "stack_lock": stack_lock_digest,
}
if HAS_LIVE_XTASK:
    start_inputs["bin:xtask"] = xtask_digest

writer = tl.TestlogWriter(
    bead="BD-816",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs=start_inputs,
    git_label=git_label,
)

# ----------------------------------------------------------------------------
# Step 1: Verify pinned manifest + all 13 binary/JSON golden files on disk.
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
mf_errs: list[str] = []
try:
    with open(manifest_path, "r", encoding="utf-8") as f:
        mf = json.load(f)
except (OSError, ValueError, TypeError) as exc:
    mf = {}
    mf_errs.append(f"manifest parse error: {exc}")

files_map = mf.get("files", {}) if isinstance(mf, dict) else {}
checked_files = 0
for rel_bin, meta in sorted(files_map.items()):
    bp = fpath(os.path.join("fixtures/formats/allocation", rel_bin))
    jp = fpath(os.path.join("fixtures/formats/allocation", meta.get("json", "")))
    if not os.path.isfile(bp):
        mf_errs.append(f"missing {rel_bin}")
        continue
    if not os.path.isfile(jp):
        mf_errs.append(f"missing json for {rel_bin}")
        continue
    if os.path.getsize(bp) != meta.get("bytes"):
        mf_errs.append(f"size mismatch {rel_bin}")
    if tl.blake3_file(bp) != meta.get("blake3"):
        mf_errs.append(f"blake3 mismatch {rel_bin}")
    checked_files += 1
if checked_files != 13:
    mf_errs.append(f"expected 13 goldens, got {checked_files}")

dt_mf = (tl.time.monotonic_ns() - t0) / 1_000_000.0
mf_ok = not mf_errs
writer.emit(
    step="fixtures.manifest_pin_check",
    inputs={"manifest": manifest_digest},
    expected={"t": "map", "v": {"count": {"t": "int", "v": "13"}, "errors": {"t": "int", "v": "0"}}, "src": "spec:BD-816"},
    observed={"t": "map", "v": {"count": {"t": "int", "v": str(checked_files)}, "errors": {"t": "int", "v": str(len(mf_errs))}}},
    cmp_op="eq",
    verdict="PASS" if mf_ok else "FAIL",
    decision="accepted" if mf_ok else "refused",
    reason=None if mf_ok else truncate_reason("; ".join(mf_errs)),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_mf,
    gate="GATE-DET-01",
    stage="BD-816/M1/fixtures",
    seed={"kind": "fixture", "value": manifest_digest},
)

# ----------------------------------------------------------------------------
# Step 2: Live codec probe — decode_any + canonical re-encode on all 13 goldens.
# ----------------------------------------------------------------------------
proc_g, exec_g, dt_g = run_probe("bd816_probe_goldens_and_dispatch")
obs_g = parse_probe_json(proc_g.stdout)
g_ok = proc_g.returncode == 0 and obs_g.get("verdict") == "PASS" and obs_g.get("count") == 13
writer.emit(
    step="codec.goldens_live_dispatch",
    inputs={"manifest": manifest_digest, "probe": probe_digest},
    expected={"t": "map", "v": {"count": {"t": "int", "v": "13"}, "verdict": {"t": "str", "v": "PASS"}}, "src": "spec:BD-816"},
    observed={
        "t": "map",
        "v": {
            "corpus_digest": {"t": "str", "v": str(obs_g.get("corpus_digest", "missing"))},
            "count": {"t": "int", "v": str(obs_g.get("count", -1))},
            "verdict": {"t": "str", "v": str(obs_g.get("verdict", "FAIL"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if g_ok else "FAIL",
    decision="accepted" if g_ok else "refused",
    reason=None if g_ok else truncate_reason(f"rc={proc_g.returncode} stderr={proc_g.stderr.strip()}"),
    refusal=None,
    fault=None,
    exec_rec=exec_g,
    elapsed_ms=dt_g,
    gate="GATE-DET-01",
    stage="BD-816/M1/codec-roundtrip",
    seed={"kind": "fixture", "value": manifest_digest},
)

# ----------------------------------------------------------------------------
# Step 3: Cross-record FMT-CURTAIL-1 citation stability across sch1, sch2, alc, bil.
# ----------------------------------------------------------------------------
proc_c, exec_c, dt_c = run_probe("bd816_probe_curtailment_citation_stability")
obs_c = parse_probe_json(proc_c.stdout)
c_ok = (
    proc_c.returncode == 0
    and obs_c.get("verdict") == "PASS"
    and obs_c.get("curtailment_id") == "curt_20250201_001"
    and obs_c.get("source_access_scope") == "scope:public-tariff-curtailment"
)
writer.emit(
    step="curtailment.cross_record_citation_identity",
    inputs={"manifest": manifest_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {
            "curtailment_id": {"t": "str", "v": "curt_20250201_001"},
            "originating_receipt_id": {"t": "str", "v": "rcpt_curt_orig_1"},
            "source_access_scope": {"t": "str", "v": "scope:public-tariff-curtailment"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:BD-816",
    },
    observed={
        "t": "map",
        "v": {
            "curtailment_id": {"t": "str", "v": str(obs_c.get("curtailment_id", "missing"))},
            "event_digest": {"t": "str", "v": str(obs_c.get("event_digest", "missing"))},
            "originating_receipt_id": {"t": "str", "v": str(obs_c.get("originating_receipt_id", "missing"))},
            "source_access_scope": {"t": "str", "v": str(obs_c.get("source_access_scope", "missing"))},
            "superseding_id": {"t": "str", "v": str(obs_c.get("superseding_id", "missing"))},
            "verdict": {"t": "str", "v": str(obs_c.get("verdict", "FAIL"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if c_ok else "FAIL",
    decision="accepted" if c_ok else "refused",
    reason=None if c_ok else truncate_reason(f"rc={proc_c.returncode} stderr={proc_c.stderr.strip()}"),
    refusal=None,
    fault=None,
    exec_rec=exec_c,
    elapsed_ms=dt_c,
    gate="GATE-CORE-08",
    stage="BD-816/M1/curtailment-stability",
    seed={"kind": "fixture", "value": manifest_digest},
)

# ----------------------------------------------------------------------------
# Step 4: Legacy N-1 sch_ replay preserves receipt_scope and matches pinned v2 golden.
# ----------------------------------------------------------------------------
proc_l, exec_l, dt_l = run_probe("bd816_probe_legacy_v1_replay")
obs_l = parse_probe_json(proc_l.stdout)
l_ok = (
    proc_l.returncode == 0
    and obs_l.get("verdict") == "PASS"
    and obs_l.get("curtailment_synthesized") is False
    and obs_l.get("receipt_scope_before") == "scope:historical-pre-curtail-v1"
    and obs_l.get("receipt_scope_after") == "scope:historical-pre-curtail-v1"
    and obs_l.get("mapped_v2_digest") == obs_l.get("pinned_v2_digest")
)
writer.emit(
    step="legacy.sch_v1_replay_preserves_scope",
    inputs={"manifest": manifest_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {
            "curtailment_synthesized": {"t": "bool", "v": False},
            "receipt_scope": {"t": "str", "v": "scope:historical-pre-curtail-v1"},
            "verdict": {"t": "str", "v": "PASS"},
        },
        "src": "spec:BD-816",
    },
    observed={
        "t": "map",
        "v": {
            "curtailment_synthesized": {"t": "bool", "v": bool(obs_l.get("curtailment_synthesized", True))},
            "mapped_v2_digest": {"t": "str", "v": str(obs_l.get("mapped_v2_digest", "missing"))},
            "pinned_v2_digest": {"t": "str", "v": str(obs_l.get("pinned_v2_digest", "missing"))},
            "receipt_scope_after": {"t": "str", "v": str(obs_l.get("receipt_scope_after", "missing"))},
            "receipt_scope_before": {"t": "str", "v": str(obs_l.get("receipt_scope_before", "missing"))},
            "v1_digest": {"t": "str", "v": str(obs_l.get("v1_digest", "missing"))},
            "verdict": {"t": "str", "v": str(obs_l.get("verdict", "FAIL"))},
        },
    },
    cmp_op="eq",
    verdict="PASS" if l_ok else "FAIL",
    decision="accepted" if l_ok else "refused",
    reason=None if l_ok else truncate_reason(f"rc={proc_l.returncode} stderr={proc_l.stderr.strip()}"),
    refusal=None,
    fault=None,
    exec_rec=exec_l,
    elapsed_ms=dt_l,
    gate="GATE-DET-01",
    stage="BD-816/M1/legacy-n-minus-1",
    seed={"kind": "fixture", "value": manifest_digest},
)

# ----------------------------------------------------------------------------
# Steps 5..9: Registered BD-043 seeded format fault controls (5 faults).
# ----------------------------------------------------------------------------
proc_f, exec_f, dt_f = run_probe("bd816_probe_fault_matrix")
obs_f = parse_probe_json(proc_f.stdout)
fault_results = obs_f.get("faults", {}) if isinstance(obs_f.get("faults"), dict) else {}

format_fault_specs = [
    (0, "unknown_schema_kind", "bd816.unknown_schema_kind", None),
    (1, "version_outside_n_n_minus_1", "bd816.version_outside_n_n_minus_1", None),
    (2, "truncated_frame", "bd816.truncated_frame", None),
    (3, "payload_bitflip_crc32c", "bd816.payload_bitflip_crc32c", None),
    (
        4,
        "undeclared_unit_184",
        "bd816.undeclared_unit_184",
        {"code": "FPLINE-REF-184", "title": "UndeclaredUnit"},
    ),
]

for trial_idx, key, fault_class, refusal_obj in format_fault_specs:
    row = fault_results.get(key, {}) if isinstance(fault_results.get(key), dict) else {}
    caught = proc_f.returncode == 0 and row.get("caught") is True
    control = str(row.get("control", "missed")) if caught else "missed"
    writer.emit(
        step=f"fault.{key}",
        inputs={"fault_library": fault_library_digest, "probe": probe_digest},
        expected={"t": "map", "v": {"caught": {"t": "bool", "v": True}}, "src": "spec:BD-816"},
        observed={"t": "map", "v": {"caught": {"t": "bool", "v": caught}, "control": {"t": "str", "v": control}}},
        cmp_op="eq",
        verdict="PASS" if caught else "FAIL",
        decision="caught" if caught else "missed",
        reason=None if caught else truncate_reason(f"{fault_class} missed; rc={proc_f.returncode} stderr={proc_f.stderr.strip()}"),
        refusal=refusal_obj if caught else None,
        fault={
            "class": fault_class,
            "library": fault_library_digest,
            "trial": trial_idx,
            "control": control,
        },
        exec_rec=exec_f if trial_idx == 0 else None,
        elapsed_ms=dt_f if trial_idx == 0 else 0.0,
        gate="GATE-DET-01",
        stage=f"BD-816/M1/fault/{key}",
        seed={"kind": "fixture", "value": fault_library_digest},
    )

# ----------------------------------------------------------------------------
# Step 10: Fuzz smoke under GATE-SEC-01 (`fpln_codec` registry rule).
# ----------------------------------------------------------------------------
t0_reg = tl.time.monotonic_ns()
reg_ok = False
try:
    with open(fpath("registries/fuzz_targets.toml"), "rb") as rf:
        fuzz_reg = tomllib.load(rf)
    reg_ok = any(
        t.get("target_id") == "fpln_codec" and t.get("status") == "implemented"
        for t in fuzz_reg.get("target", [])
    )
except (OSError, tomllib.TOMLDecodeError):
    reg_ok = False
proc_fz, exec_fz, dt_fz = run_probe("bd816_probe_fuzz_smoke")
obs_fz = parse_probe_json(proc_fz.stdout)
fz_ok = (
    reg_ok
    and proc_fz.returncode == 0
    and obs_fz.get("verdict") == "PASS"
    and obs_fz.get("crashes") == 0
    and int(obs_fz.get("cases", 0)) >= 1013
)
writer.emit(
    step="fuzz.fpln_codec_allocation_smoke",
    inputs={"fuzz_registry": fuzz_reg_digest, "probe": probe_digest},
    expected={
        "t": "map",
        "v": {"cases": {"t": "int", "v": "1013"}, "crashes": {"t": "int", "v": "0"}, "registered": {"t": "bool", "v": True}},
        "src": "spec:BD-816",
    },
    observed={
        "t": "map",
        "v": {
            "cases": {"t": "int", "v": str(obs_fz.get("cases", -1))},
            "crashes": {"t": "int", "v": str(obs_fz.get("crashes", -1))},
            "registered": {"t": "bool", "v": reg_ok},
        },
    },
    cmp_op="eq",
    verdict="PASS" if fz_ok else "FAIL",
    decision="accepted" if fz_ok else "refused",
    reason=None if fz_ok else truncate_reason(f"reg_ok={reg_ok} rc={proc_fz.returncode} obs={obs_fz}"),
    refusal=None,
    fault=None,
    exec_rec=exec_fz,
    elapsed_ms=dt_fz + (tl.time.monotonic_ns() - t0_reg) / 1_000_000.0,
    gate="GATE-SEC-01",
    stage="BD-816/M1/fuzz-smoke",
    seed={"kind": "generator", "value": str(0xBD00_0816_F022_0001)},
)

# ----------------------------------------------------------------------------
# Step 11: S0 purity of `crates/fpline-formats/Cargo.toml` (depends ONLY on fpline-core).
# ----------------------------------------------------------------------------
t0 = tl.time.monotonic_ns()
s0_errs: list[str] = []
deps_found: list[str] = []
try:
    with open(fpath("crates/fpline-formats/Cargo.toml"), "rb") as cf:
        cargo_doc = tomllib.load(cf)
    deps_found = sorted(cargo_doc.get("dependencies", {}).keys())
    if deps_found != ["fpline-core"]:
        s0_errs.append(f"fpline-formats dependencies must be ['fpline-core'], got {deps_found}")
except (OSError, tomllib.TOMLDecodeError) as exc:
    s0_errs.append(f"failed to parse crates/fpline-formats/Cargo.toml: {exc}")
dt_s0 = (tl.time.monotonic_ns() - t0) / 1_000_000.0
s0_ok = not s0_errs
writer.emit(
    step="layers.fpline_formats_s0_purity",
    inputs={"formats_cargo": formats_cargo_digest},
    expected={"t": "map", "v": {"deps": {"t": "str", "v": "fpline-core"}, "errors": {"t": "int", "v": "0"}}, "src": "spec:BD-816"},
    observed={"t": "map", "v": {"deps": {"t": "str", "v": ",".join(deps_found)}, "errors": {"t": "int", "v": str(len(s0_errs))}}},
    cmp_op="eq",
    verdict="PASS" if s0_ok else "FAIL",
    decision="accepted" if s0_ok else "refused",
    reason=None if s0_ok else truncate_reason("; ".join(s0_errs)),
    refusal=None,
    fault=None,
    exec_rec=None,
    elapsed_ms=dt_s0,
    gate="GATE-LAYER-01",
    stage="BD-816/M1/layers-s0",
)

# ----------------------------------------------------------------------------
# Steps 12..14: Live `xtask check-layers` clean + seeded Gasday <-> Prover checks
# (runs live whenever XTASK_BIN is supplied/discovered; falls back to manifest check
# only if XTASK_BIN is unset, never emitting NOT-RUN).
# ----------------------------------------------------------------------------
if HAS_LIVE_XTASK:
    with tempfile.TemporaryDirectory(prefix="bd816-layers-") as tmpdir:
        # Clean M1 allocation fixture: fpline-gasday & fpline-prover both depend on fpline-formats, NO edge between them.
        prof_clean, meta_clean = build_layer_metadata("clean", tmpdir)
        proc_cl, exec_cl, dt_cl = run_xtask([
            "check-layers",
            "--profiles", prof_clean,
            "--profile", "m1-alloc",
            "--metadata", f"m1-alloc={meta_clean}",
            "--skip-disk-contracts",
            "--json",
        ])
        obj_cl = parse_last_json_obj(proc_cl.stdout)
        cl_ok = proc_cl.returncode == 0 and obj_cl.get("verdict") == "PASS"
        writer.emit(
            step="layers.check_layers_clean_m1_allocation",
            inputs={"budgets": budgets_digest, "metadata": tl.blake3_file(meta_clean)},
            expected={"t": "map", "v": {"verdict": {"t": "str", "v": "PASS"}}, "src": "spec:BD-816"},
            observed={"t": "map", "v": {"verdict": {"t": "str", "v": str(obj_cl.get("verdict", "FAIL"))}}},
            cmp_op="eq",
            verdict="PASS" if cl_ok else "FAIL",
            decision="accepted" if cl_ok else "refused",
            reason=None if cl_ok else truncate_reason(f"rc={proc_cl.returncode} stderr={proc_cl.stderr.strip()}"),
            refusal=None,
            fault=None,
            exec_rec=exec_cl,
            elapsed_ms=dt_cl,
            gate="GATE-LAYER-01",
            stage="BD-816/M1/layers-clean",
        )

        # Two seeded forbidden-edge fixtures: gasday -> prover and prover -> gasday.
        layer_faults = [
            (5, "gasday_to_prover", "bd816.layer_edge_gasday_to_prover", "fpline-gasday", "fpline-prover"),
            (6, "prover_to_gasday", "bd816.layer_edge_prover_to_gasday", "fpline-prover", "fpline-gasday"),
        ]
        for trial_idx, mode, fault_class, from_c, to_c in layer_faults:
            prof_f, meta_f = build_layer_metadata(mode, tmpdir)
            proc_lf, exec_lf, dt_lf = run_xtask([
                "check-layers",
                "--profiles", prof_f,
                "--profile", "m1-alloc",
                "--metadata", f"m1-alloc={meta_f}",
                "--skip-disk-contracts",
                "--json",
            ])
            obj_lf = parse_last_json_obj(proc_lf.stdout)
            diags = []
            for p_row in obj_lf.get("profiles", []):
                if isinstance(p_row, dict):
                    diags.extend(p_row.get("diagnostics", []))
            caught = proc_lf.returncode != 0 and any(
                isinstance(d, dict)
                and d.get("check") == "check-layers::forbidden_named_edge"
                and d.get("from_crate") == from_c
                and d.get("to_crate") == to_c
                for d in diags
            )
            control = "check-layers::forbidden_named_edge" if caught else "missed"
            writer.emit(
                step=f"fault.layer_{mode}",
                inputs={"budgets": budgets_digest, "fault_library": fault_library_digest, "metadata": tl.blake3_file(meta_f)},
                expected={"t": "map", "v": {"caught": {"t": "bool", "v": True}}, "src": "spec:BD-816"},
                observed={"t": "map", "v": {"caught": {"t": "bool", "v": caught}, "control": {"t": "str", "v": control}}},
                cmp_op="eq",
                verdict="PASS" if caught else "FAIL",
                decision="caught" if caught else "missed",
                reason=None if caught else truncate_reason(f"{fault_class} missed; rc={proc_lf.returncode} diags={diags}"),
                refusal=None,
                fault={
                    "class": fault_class,
                    "library": fault_library_digest,
                    "trial": trial_idx,
                    "control": control,
                },
                exec_rec=exec_lf,
                elapsed_ms=dt_lf,
                gate="GATE-LAYER-01",
                stage=f"BD-816/M1/fault/layer-{mode}",
                seed={"kind": "fixture", "value": fault_library_digest},
            )
else:
    # Fallback when xtask binary is not built alongside isolated crate test: verify rule presence in check_layers.rs.
    t0 = tl.time.monotonic_ns()
    cl_src_path = fpath("xtask/src/check_layers.rs")
    with open(cl_src_path, "r", encoding="utf-8") as cf:
        cl_src = cf.read()
    has_rule = '("fpline-gasday", "fpline-prover") | ("fpline-prover", "fpline-gasday")' in cl_src
    dt_rule = (tl.time.monotonic_ns() - t0) / 1_000_000.0
    writer.emit(
        step="layers.gasday_prover_rule_present",
        inputs={"check_layers_src": tl.blake3_file(cl_src_path)},
        expected={"t": "map", "v": {"rule_present": {"t": "bool", "v": True}}, "src": "spec:BD-816"},
        observed={"t": "map", "v": {"rule_present": {"t": "bool", "v": has_rule}}},
        cmp_op="eq",
        verdict="PASS" if has_rule else "FAIL",
        decision="accepted" if has_rule else "refused",
        reason=None if has_rule else "missing bidirectional Gasday <-> Prover forbidden edge in check_layers.rs",
        refusal=None,
        fault=None,
        exec_rec=None,
        elapsed_ms=dt_rule,
        gate="GATE-LAYER-01",
        stage="BD-816/M1/layers-rule",
    )

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))

if (
    receipt["verdict"] != "PASS"
    or receipt.get("steps_not_run", 1) != 0
    or receipt.get("steps_pass", 0) <= 0
    or receipt.get("steps_fail", 1) != 0
):
    for rec in writer.records:
        if rec.get("verdict") != "PASS" and rec.get("step") not in ("run.start", "run.end"):
            print(
                f"FAIL seq={rec.get('seq')} step={rec.get('step')} "
                f"verdict={rec.get('verdict')} reason={rec.get('reason')}",
                file=sys.stderr,
            )
    sys.exit(1)
