"""Checks the BD-042 probe's log against the schema, the validator and the current sources."""

import json
import pathlib
import sys

import testlog_v1 as tl
from bd020_schema import FrameSchema, InvalidFrame, load_json

log_path = pathlib.Path(sys.argv[1])
summary = json.loads(sys.argv[2])
xtask_opt = sys.argv[3]
for k in ("log_digest", "raw_log_digest", "trace_digest", "cas_restored_exact", "mutated_rejected", "verdict"):
    if k not in summary:
        raise SystemExit(f"harness_sample: missing summary key {k}")
disk_bytes = log_path.read_bytes()
lines = tl.ndjson_lines(disk_bytes)
# Compare parsed JSON structure on every line. Stream ordering, evidence,
# canonical wire bytes and registry membership belong to the full validator.
root = pathlib.Path.cwd()
schema = FrameSchema(load_json((root / "crates/fpline-coupon/schema/testlog-1.json").read_bytes()))
corpus = root / "data/fixtures/testlog"
rust_shapes = summary["structural"]
files = sorted(corpus.glob("*/*.ndjson"))
if len(files) < 36 or set(rust_shapes) != {p.relative_to(corpus).as_posix() for p in files}:
    raise SystemExit("harness_sample: incomplete structural fixture coverage")
if tl.golden_self_test() != len(files):
    raise SystemExit("harness_sample: incomplete Python validator fixture coverage")
structural_errors = {"V-01", "V-02", "V-03", "V-16", "V-17", "V-19"}
for path in files:
    name = path.relative_to(corpus).as_posix()
    shapes = []
    for raw in tl.ndjson_lines(path.read_bytes()):
        try:
            schema.validate(load_json(raw.encode("utf-8")))
        except InvalidFrame:
            shapes.append(False)
        else:
            shapes.append(True)
    bad_lines = [i for i, ok in enumerate(shapes) if not ok]
    expected_bad = [1] if path.parent.name == "invalid" and path.stem in structural_errors else []
    if not shapes or shapes != rust_shapes[name] or bad_lines != expected_bad:
        raise SystemExit(f"harness_sample: {name} schema={shapes} rust={rust_shapes[name]} expected failures={expected_bad}")
for raw in lines:
    schema.validate(load_json(raw.encode("utf-8")))
if not summary["cas_restored_exact"] or summary["mutated_rejected"] != 22 or summary["verdict"] != "PASS":
    bad = [
        (r.get("step"), r.get("reason"), (r.get("exec") or {}).get("exit"))
        for r in (json.loads(ln) for ln in lines)
        if r.get("verdict") == "FAIL"
    ]
    raise SystemExit(f"harness_sample: unexpected summary {summary} failing_steps={bad}")
start = json.loads(lines[0])
manifest = start["observed"]["v"]
if manifest["runner"] != tl.runner_identity() or manifest["determinism_lane"]["v"] != tl.detect_lane():
    raise SystemExit("harness_sample: runner identity or determinism lane differs from the worker")
coupon = root / "crates/fpline-coupon"
sources = ("src/testlog/mod.rs", "src/testlog/validator.rs", "src/testlog/schema.rs",
           "schema/testlog-1.json", "tests/e2e_bd_042.rs")
if manifest["harness"]["v"] != tl.blake3_bytes(b"".join((coupon / p).read_bytes() for p in sources)):
    raise SystemExit("harness_sample: probe was built from different testlog sources")
for role, path in (("fixtures", "data/fixtures/testlog/capture_records.json"), ("stack_lock", "franken-stack.lock"),
                   ("registry", "registries/refusals.toml"), ("gates", "registries/gates.toml"),
                   ("tolerances", "registries/tolerances.toml")):
    if start["inputs"].get(role) != tl.blake3_file(str(root / path)):
        raise SystemExit(f"harness_sample: stale run.start input {role}")
if not tl.BLAKE3_RE.fullmatch(start["inputs"].get("lab_profile", "")):
    raise SystemExit("harness_sample: missing lab case digest")
bin_digs = {k[4:]: v for k, v in start["inputs"].items() if k.startswith("bin:")}
if xtask_opt:
    if summary.get("xtask_ran") is not True:
        raise SystemExit(f"harness_sample: xtask_opt set but xtask_ran={summary.get('xtask_ran')!r}")
    want_xtask = tl.blake3_file(xtask_opt)
    if bin_digs.get("xtask") != want_xtask:
        raise SystemExit(f"harness_sample: bin:xtask digest mismatch {bin_digs.get('xtask')!r} != {want_xtask!r}")
required_exec = frozenset({"exec.xtask_check_layers", "exec.xtask_check_scope"}) if xtask_opt else frozenset()
log_dig, trace_dig = tl.validate_log_bytes(
    disk_bytes, expected_bead="BD-042", expected_bin_digests=bin_digs, log_path=log_path,
    require_exec_steps=required_exec, registries=tl.TestlogRegistries(root / "registries"),
    canaries=frozenset({"CANARY_RESTRICTED_BD042_TOKEN"}),
)
if log_dig != summary["raw_log_digest"]:
    raise SystemExit(f"harness_sample: raw_log_digest mismatch {log_dig} != {summary['raw_log_digest']}")
if not (isinstance(summary["log_digest"], str) and summary["log_digest"].startswith("blake3:") and len(summary["log_digest"]) == 71):
    raise SystemExit(f"harness_sample: invalid CAS log_digest {summary['log_digest']!r}")
steps = {json.loads(ln)["step"] for ln in lines}
req_steps = ["run.start", "lab.seeded_run", "cas.write", "cas.read", "validate.self", "replay.crash_pack", "run.end"]
req_steps.extend(sorted(required_exec))
for req in req_steps:
    if req not in steps:
        raise SystemExit(f"harness_sample: missing step {req}")
if trace_dig != summary["trace_digest"]:
    raise SystemExit(f"harness_sample: trace_digest mismatch {trace_dig} != {summary['trace_digest']}")
print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
