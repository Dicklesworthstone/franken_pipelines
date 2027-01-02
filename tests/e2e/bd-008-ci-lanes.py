import copy
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import shlex
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib

import testlog_v1 as tl

REPO_ROOT = os.environ["FPLINE_E2E_REPO_ROOT"]
XTASK_BIN = os.environ["FPLINE_E2E_XTASK_BIN"]
LOG_PATH = os.environ["FPLINE_E2E_LOG_PATH"]
SCRIPT_PATH = os.environ["FPLINE_E2E_SCRIPT_PATH"]

REF_PREFIX = "FPLINE" + "-REF-"
GATE = "GATE-DET-01"
STAGE = "GATE-DET-01/M0/ci-lanes"

LANES = [
    ("L1", "x86_64-unknown-linux-gnu", "debug"),
    ("L2", "x86_64-unknown-linux-gnu", "release"),
    ("L3", "aarch64-apple-darwin", "debug"),
    ("L4", "aarch64-apple-darwin", "release"),
]
DSR_RECIPE_SHA256 = {
    "debug": "5a561f6af61c758b39cfcc6da1369ef79257d59309b942f97fc18ab12861f276",
    "release": "369d4608673987c8d3229ae610db718ddc46279e8d64633b092899d883e037ba",
}

REQUIRED_14_CHECKS = [
    "check-roster",
    "check-scaffold",
    "check-contract",
    "check-budgets",
    "check-layers",
    "check-scope",
    "check-deps",
    "check-stack-lock",
    "check-cx",
    "check-names",
    "check-lifts",
    "check-flags",
    "check-claims",
    "check-ci",
]


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


bin_digest = tl.blake3_file(XTASK_BIN)
lanes_digest = tl.blake3_file(fpath("docs/delivery/lanes.toml"))
driver_path = fpath("tests/ci/bd-008-lane.sh")
driver_digest = tl.blake3_file(driver_path)
dsr_inputs = {
    "lane_driver": driver_digest,
    "aggregate_driver": tl.blake3_file(fpath("tests/ci/bd-008-aggregate.sh")),
    "dsr_debug": tl.blake3_file(fpath("docs/delivery/bd-008-dsr-debug.yaml")),
    "dsr_release": tl.blake3_file(fpath("docs/delivery/bd-008-dsr-release.yaml")),
}
roster_digest = tl.blake3_file(fpath("docs/delivery/roster.toml"))
lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
profiles_digest = tl.blake3_file(fpath("registries/build_profiles.toml"))
golden_mf_digest = tl.blake3_file(fpath("data/golden/bd-008/manifest.json"))
fixtures_mf_digest = tl.blake3_file(fpath("data/fixtures/bd-008/manifest.json"))
rulings_digest = tl.blake3_file(fpath("data/golden/bd-008/lead-rulings.md"))
ka_mf_path = fpath("fixtures/golden/det/ka-sub-12/manifest.toml")
ka_mf_digest = tl.blake3_file(ka_mf_path)
with open(ka_mf_path, "rb") as ka_fh:
    KA_PINS = tomllib.load(ka_fh)
    KA_SUB_12_OUT_DIGEST = KA_PINS["expected_output_blake3"]

FORMATS_OUTPUTS_FIXTURE = {
    "schema": "fpline.bd013_encoded_outputs/1",
    **{key: tl.blake3_bytes(key.encode()) for key in ("fmt_qty_1_v1", "fmt_testlog_1_v1", "kit_dispatch_v3")},
}
# check-ci canonicalizes manifest keys in sorted order before hashing.
FORMATS_OUT_DIGEST = tl.blake3_bytes(
    tl.canonical_json(dict(sorted(FORMATS_OUTPUTS_FIXTURE.items()))).encode("utf-8")
)

git_label, commit_dig = tl.commit_digest(
    REPO_ROOT, [lanes_digest, *dsr_inputs.values(), lock_digest, golden_mf_digest]
)
cand_rev = git_label if len(git_label) >= 7 else "0000000"

writer = tl.TestlogWriter(
    bead="BD-008",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="bootstrap-xtask",
    start_inputs={
        "bin:xtask": bin_digest,
        "commit": commit_dig,
        "fixtures": fixtures_mf_digest,
        "golden_manifest": golden_mf_digest,
        "ka_sub_12_manifest": ka_mf_digest,
        "lanes": lanes_digest,
        "lead_rulings": rulings_digest,
        "mutation_library": fixtures_mf_digest,
        "registry": profiles_digest,
        "roster": roster_digest,
        "stack_lock": lock_digest,
        **dsr_inputs,
    },
    git_label=git_label,
)

base_inputs = {
    "bin:xtask": bin_digest,
    "ka_sub_12_manifest": ka_mf_digest,
    "lanes": lanes_digest,
    "roster": roster_digest,
    "stack_lock": lock_digest,
    **dsr_inputs,
}


def has_ref_leak(stdout: str, stderr: str) -> bool:
    return (REF_PREFIX in stdout) or (REF_PREFIX in stderr)


def run_step(
    *,
    step: str,
    argv: list[str],
    inputs: dict[str, str],
    expect_rc: int,
    expected_src: str,
    fault: dict | None = None,
    extra_check=None,
    cwd: str = REPO_ROOT,
) -> tuple[bool, dict | None]:
    proc, exec_rec, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, cwd)
    leak = has_ref_leak(proc.stdout, proc.stderr)
    parsed = None
    out_s = proc.stdout.strip()
    if out_s.startswith("{"):
        try:
            parsed = json.loads(out_s)
        except json.JSONDecodeError:
            parsed = None
    rc_ok = proc.returncode == expect_rc
    extra_ok, extra_msg = (True, "")
    if extra_check is not None:
        extra_ok, extra_msg = extra_check(proc.stdout, proc.stderr, parsed)
    ok = rc_ok and (not leak) and extra_ok
    reason = None
    if not ok:
        parts = []
        if not rc_ok:
            parts.append(f"rc={proc.returncode} expected={expect_rc}")
        if leak:
            parts.append("leaked product refusal code in CI diagnostic")
        if not extra_ok:
            parts.append(extra_msg)
        reason = "; ".join(parts)
    if fault is not None:
        fault = dict(fault)
        if not ok:
            fault["control"] = "missed"
    writer.emit(
        step=step,
        inputs=inputs,
        expected={**tl.capture_typed_value({"rc": expect_rc, "no_product_refusal": True}), "src": expected_src},
        observed=tl.capture_typed_value({
            "rc": proc.returncode,
            "no_product_refusal": not leak,
            "verdict_json": parsed.get("verdict") if isinstance(parsed, dict) else None,
        }),
        cmp_op="eq",
        verdict="PASS" if ok else "FAIL",
        decision="accepted" if expect_rc == 0 else "refused",
        reason=reason,
        refusal=None,
        fault=fault,
        exec_rec=exec_rec,
        elapsed_ms=dt,
        gate=GATE,
        stage=STAGE,
    )
    return ok, parsed


def init_fixture_checkout(checkout: Path, files: list[str]) -> tuple[str, dict[str, str]]:
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)

    def git(*args: str) -> str:
        return subprocess.check_output(["git", *args], cwd=checkout, env=env, text=True, timeout=15).strip()

    git("init", "--quiet", "--template=")
    git("add", "--", *files)
    git("-c", "user.name=BD-008", "-c", "user.email=bd008@example.invalid", "-c", "commit.gpgSign=false",
        "commit", "--quiet", "-m", "BD-008 synthetic test inputs")
    return git("rev-parse", "--verify", "HEAD"), env


QUALIFYING_PROFILES = ["m0", "m0-kill-fsql"]
# BLAKE3 of independently canonicalized fixture TOML, including process defaults.
QUALIFYING_PROFILE_DIGEST = "blake3:f2ef3fdca1b790e7ce6c601688d2f7b9958381dfeed21f7ff3836068ef9050d7"

# The isolated collector fixture has no compiled numeric kernel. Use a
# separately pinned, ordered binary64 sequence and its own manifest so a
# synthetic receipt can never qualify against the repository's real golden.
FIXTURE_ORDERED = b"".join(struct.pack("<Bd", 0, n) for n in range(10_000))
FIXTURE_KA_B3 = "blake3:9885cb76495d16b64074b3b778bfc6b4e77f2af2a972e0f8449e46d858e1c473"
FIXTURE_KA_SHA = "6299c74cf299fe0199dd1fd54036e6148d58537c04a6c02447751c3e7de45360"
KA_PATH = "fixtures/golden/det/ka-sub-12/manifest.toml"


def qualification_checkout(checkout: Path) -> tuple[str, str]:
    # The aggregate re-resolves the declared features through real, offline
    # Cargo metadata. Use a dependency-free workspace with both profiles active.
    package = "bd008-provenance-fixture"
    profile_row = '''
binaries = ["fixture"]
target_triple = "x86_64-unknown-linux-gnu"
milestone = "M0"
fallbacks = []
edge_classes_allowed = ["normal"]
[profile.features]
bd008-provenance-fixture = ["qualifying"]
[profile.process]
fixture = { os_user = "fixture", package = "bd008-provenance-fixture", uses_runtime = false }
'''
    profile_toml = "schema = 1\n" + "".join(f'\n[[profile]]\nid = "{name}"{profile_row}' for name in QUALIFYING_PROFILES)
    # The empty [workspace] table makes the fixture its own workspace root. The
    # temporary directory can sit inside the repository (RCH points TMPDIR at
    # .rch-tmp/ under the project), and without it Cargo walks up to the
    # repository's workspace manifest and refuses the fixture package.
    authored = {
        "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md": "# Synthetic BD-008 candidate\n",
        KA_PATH: (
            '# Synthetic BD-008 collector test sequence 0..9999\n'
            'count = 10000\noutput_bytes = 90000\n'
            f'inputs_blake3 = "{KA_PINS["inputs_blake3"]}"\ninputs_sha256 = "{KA_PINS["inputs_sha256"]}"\n'
            f'expected_output_blake3 = "{FIXTURE_KA_B3}"\nexpected_output_sha256 = "{FIXTURE_KA_SHA}"\n'
        ),
        "Cargo.toml": f'[package]\nname = "{package}"\nversion = "0.0.0"\nedition = "2024"\n[features]\nqualifying = []\n[workspace]\n',
        "Cargo.lock": f'version = 4\n\n[[package]]\nname = "{package}"\nversion = "0.0.0"\n',
        "src/lib.rs": "//! Metadata-only qualification fixture.\n",
        "registries/build_profiles.toml": profile_toml,
    }
    for name, contents in authored.items():
        path = checkout / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(contents, encoding="utf-8")

    fuzz_registry = "registries/fuzz_targets.toml"
    targets = tomllib.loads(Path(fpath(fuzz_registry)).read_text(encoding="utf-8"))["target"]
    codec = next(target for target in targets if target["target_id"] == "fpln_codec")
    corpus_manifest = Path(codec["corpus_manifest"])
    corpus = json.loads(Path(fpath(str(corpus_manifest))).read_bytes())["fixtures"]
    pinned = ["docs/delivery/lanes.toml", "docs/delivery/roster.toml", "data/golden/bd-008/lead-rulings.md",
              "franken-stack.lock", fuzz_registry, str(corpus_manifest),
              *(f"docs/delivery/bd-008-dsr-{mode}.yaml" for mode in DSR_RECIPE_SHA256),
              *(str(corpus_manifest.parent / item["path"]) for item in corpus)]
    for name in pinned:
        path = checkout / name
        path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(fpath(name), path)
    candidate, _ = init_fixture_checkout(checkout, [*authored, *pinned])
    return candidate, codec["corpus_digest"]


def qualifying_profile_reports(profile_digest: str, lock: str) -> dict[str, bytes]:
    # Recorded gate reports are fixture data. Their parser, digest checks, and
    # active-profile metadata comparison are the production aggregate checks.
    metadata = "cargo metadata --locked --offline"
    active = {"verdict": "PASS", "invocation": metadata}
    reports = {
        "check-deps": ({"mode": "live_profiles", "manifest_digest": profile_digest}, "profile_id", {
            "verdict": "PASS", "evidence": {"metadata_invocation": metadata, "processes": [{
                "metadata_digest": lock, "unit_graph_digest": lock,
                "check_deps": {"verdict": "PASS"}, "cargo_deny": {"verdict": "PASS"},
            }]},
        }),
        "check-layers": ({}, "profile", {**active, "packages_checked": 1}),
        "check-scope": ({}, "profile", {**active, "crates": ["bd008-provenance-fixture"]}),
        "check-stack-lock": ({"pins": {"verdict": "PASS"}}, "profile_id", {
            **active, "unit_graph_invocation": "cargo check --unit-graph --locked --package bd008-provenance-fixture",
            "lock_digest": lock, "inventory_digest": lock, "resolved_graph_digest": lock,
            "unit_graph_digest": lock, "inventory": {},
        }),
    }
    return {gate: tl.canonical_json({
        "check": gate, "evidence_class": "live", "profiles_digest": profile_digest,
        "activation_history": "current_workspace_snapshot_only", "verdict": "PASS", **header,
        "profiles": [{key: name, **row} for name in QUALIFYING_PROFILES],
    }).encode() for gate, (header, key, row) in reports.items()}


def core_fixture(directory: Path, lane: dict, manifest_pin: str) -> bytes:
    # Synthetic collector input only. Use the real writer and its V-01..V-22
    # checks so the summary, run boundaries, log and trace are related.
    directory.mkdir()
    header = f"# BD-008 {lane['lane_id']} {lane['candidate_rev']}\n"
    checks = header + "".join(f"{key}={value}\n" for key, value in lane["checks"].items())
    (directory.parent / f"{lane['lane_id']}-checks.kv").write_text(checks, encoding="utf-8")
    result = dict(count=10000, verdict="PASS", mpfr_within_bound=True,
                  inputs_blake3=KA_PINS["inputs_blake3"], inputs_sha256=KA_PINS["inputs_sha256"],
                  output_blake3=FIXTURE_KA_B3, output_sha256=FIXTURE_KA_SHA)
    (directory / "ka-sub-12.txt").write_text(
        header + "test bd012_probe_ka_sub_12 ... BD012_JSON:" + tl.canonical_json(result) + "\n", encoding="utf-8")
    if lane["lane_id"] != "L3":
        (directory / "ka-sub-12.bin").write_bytes(FIXTURE_ORDERED)
    probe = {
        "schema": "fpline.bd012_lane_receipt/1", "verdict": "PASS", "lane_id": lane["lane_id"],
        "lane_machine": "x86_64-linux" if lane["target"] == LANES[0][1] else "aarch64-darwin",
        "lane_profile": lane["mode"], "target_triple": lane["target"], "toolchain": lane["toolchain"],
        "ka_sub_12_inputs_blake3": KA_PINS["inputs_blake3"],
        "ka_sub_12_output_blake3": FIXTURE_KA_B3, "ka_sub_12_output_sha256": FIXTURE_KA_SHA,
    }
    receipt = tl.canonical_json(probe) + "\n"
    candidate = lane["candidate_rev"]
    fixture = tl.TestlogWriter("BD-012", REPO_ROOT, SCRIPT_PATH, "m0", {
        "commit": tl.blake3_bytes(candidate.encode()), "fixtures": manifest_pin,
        "registry": lanes_digest, "stack_lock": lane["stack_lock_digest"], "mutation_library": fixtures_mf_digest,
    }, candidate)
    for name in (
        "provenance.lane_and_fd_core_00_pins", "hash.official_blake3_vectors", "det.ka_sub_12_golden",
        "det.sqrt_independent_oracle", "properties.reduction_nan_isolation", "world_and_classification.corpus_and_schema",
        "mutation.clippy_k_crate_platform_exp", "mutation.clippy_k_crate_direct_libm",
        "mutation.clippy_k_crate_direct_libm_expf", "mutation.clippy_mul_add_outside_det",
        "mutation.clippy_k_crate_direct_libm_erf", "control.clippy_allowed_sqrt_and_det",
        "closure.no_frankensim_no_lift_row", "lane.emit_and_validate_receipt",
    ):
        pins, value = {}, {"t": "str", "v": "synthetic BD-008 fixture"}
        if name == "det.ka_sub_12_golden":
            pins["ka_sub_12_manifest"] = manifest_pin
            value = {"t": "map", "v": {"output_blake3": {"t": "digest", "v": FIXTURE_KA_B3}}}
        elif name == "lane.emit_and_validate_receipt":
            pins["lane_receipt"] = tl.blake3_bytes(receipt.encode())
        fault = (dict(library=fixtures_mf_digest, trial=len(fixture.records), control="clippy",
                      **{"class": "synthetic.compile_failure"}) if name.startswith("mutation.") else None)
        fixture.emit(step=name, inputs=pins, expected={**value, "src": "spec:BD-008/fixture"},
                     observed=value, cmp_op="eq", verdict="PASS", decision="caught" if fault else "accepted",
                     reason=None, refusal=None, fault=fault, exec_rec=None, elapsed_ms=0.0)
    summary = fixture.finish_and_write(str(directory / "testlog.ndjson"))
    summary.update(log_path="testlog.ndjson", candidate_rev=candidate, lane_id=lane["lane_id"],
                   dsr_config_digest=lane["dsr_config_digest"], lane_receipt=receipt)
    return (tl.canonical_json(summary) + "\n").encode()


def codec_outputs(root: Path) -> dict:
    goldens = root / "fixtures/golden/formats"
    qty = bytearray(b"fpline.bd013.fmt_qty_1_v1/1\0")
    quantities = sorted((goldens / "fmt-qty-1/v1").glob("*.bin"))
    assert len(quantities) == 11
    for path in quantities:
        for data in (path.stem.encode(), path.read_bytes()):
            qty.extend(struct.pack("<Q", len(data)))
            qty.extend(data)
    return {
        "schema": "fpline.bd013_encoded_outputs/1",
        "fmt_qty_1_v1": tl.blake3_bytes(bytes(qty)),
        "fmt_testlog_1_v1": tl.blake3_file(str(goldens / "fmt-testlog-1/v1/protocol.ndjson")),
        "kit_dispatch_v3": tl.blake3_file(str(goldens / "kit-dispatch/v3.bin")),
    }


def codec_fixture(stage: Path, receipt: dict, manifest: str) -> tuple[bytes, bytes]:
    """Synthetic protocol input for the parser. No encoder is run by this fixture."""
    candidate = receipt["candidate_rev"]
    binary = tl.blake3_bytes(b"BD-008 synthetic codec probe fixture")
    fixture = tl.TestlogWriter("BD-013", REPO_ROOT, SCRIPT_PATH, "m0", {
        "commit": tl.blake3_bytes(candidate.encode()), "fixtures": manifest,
        "registry": lanes_digest, "stack_lock": receipt["stack_lock_digest"],
        "mutation_library": manifest, "bin:fpline_formats_test": binary,
    }, candidate)
    # The fixture describes the target in its receipt, independent of which
    # machine runs the parser tests. The outer testlog retains the real host.
    fixture.records[0]["observed"]["v"]["determinism_lane"]["v"] = receipt["lane_machine"]
    for step, probe in (
        ("goldens.manifest_and_governance", None),
        ("mutation.fpln_codec_separate_24h_receipt_false", None),
        ("crc32c.rfc3720_independent_oracle", "crc32c_vectors"),
        ("qty.fmt_qty_1_v1_goldens_roundtrip", "qty_goldens"),
        ("dispatch.n_and_n_minus_1_and_archived", "kit_dispatch"),
        ("testlog.fmt_testlog_1_v1_protocol", "testlog_v1"),
        ("mutation.crc_bitflip", "mutations"),
        ("mutation.truncated", "mutations"),
        ("mutation.bad_magic", "mutations"),
        ("mutation.unsupported_version", "mutations"),
        ("mutation.oversized_length", "mutations"),
        ("mutation.trailing_bytes_and_duplicate_key", "mutations"),
        ("mutation.canonical_float_nan_and_neg_zero", "mutations"),
        ("fuzz.fpln_codec_seeded_smoke", "fuzz_smoke"),
        ("lane.emit_and_validate_receipt", None),
    ):
        execution = None
        if probe:
            execution = dict(bin="fpline_formats_test", bin_digest=binary,
                             argv=["fpline_formats_test", "--exact", f"bd013_probe_{probe}", "--ignored", "--nocapture"],
                             env={}, exit=0, signal=None, outcome="exit_no_envelope", envelope_digest=None,
                             envelope_event=None, anchor_before=None, anchor_after=None, certs=[])
        pins = {}
        if step == "lane.emit_and_validate_receipt":
            pins["lane_receipt"] = tl.blake3_bytes(tl.canonical_json(receipt).encode())
        fault = (dict(library=manifest, trial=len(fixture.records), control="codec",
                      **{"class": "synthetic.codec"}) if step.startswith("mutation.") else None)
        value = {"t": "str", "v": "synthetic BD-008 fixture"}
        if probe == "fuzz_smoke":
            value = tl.capture_typed_value({"cases": 5000, "crashes": 0})
        elif step == "lane.emit_and_validate_receipt":
            value = tl.capture_typed_value({"lane": receipt["lane_machine"], "errors": 0, "verdict": "PASS"})
        fixture.emit(step=step, inputs=pins, expected={**value, "src": "spec:BD-008/fixture"},
                     observed=value, cmp_op="eq", verdict="PASS", decision="caught" if fault else "accepted",
                     reason=None, refusal=None, fault=fault, exec_rec=execution, elapsed_ms=0.0)
    summary = fixture.finish_and_write(str(stage))
    summary.update(candidate_rev=candidate, lane_id=receipt["lane_id"])
    return (tl.canonical_json(summary) + "\n").encode(), stage.read_bytes()


def check_codec_binding(checkout: Path, receipts: Path, inputs: dict, summary: bytes, log: bytes) -> None:
    lane = receipts / "L3.json"
    directory = receipts / "L3-formats"
    report = directory / "testlog-summary.json"
    records = directory / "testlog.ndjson"
    receipt = directory / "receipt.json"
    original = receipt.read_bytes()
    trial = 58

    def reject(name, detail):
        nonlocal trial
        pins = {p.name: tl.blake3_file(str(p)) for p in (lane, report, records, receipt) if p.exists()}
        run_step(step=f"mutation.dsr_formats_{name}",
                 argv=["check-ci", "--root", str(checkout), "--validate-receipt", str(lane), "--json"],
                 inputs={**inputs, **pins}, expect_rc=1, expected_src="BD-008/dsr-codec-binding",
                 fault={"class": "dsr_formats_evidence", "library": fixtures_mf_digest, "trial": trial,
                        "control": "check-ci::validate-receipt"},
                 extra_check=lambda _o, _e, p: (
                     any(d.startswith(("ci_formats_receipt", "ci_receipt_digest")) and detail in d
                         for d in (p or {}).get("diagnostics", [])),
                     f"expected codec rejection for {detail}: {p}"))
        trial += 1

    def encode(value):
        return (tl.canonical_json(value) + "\n").encode()

    reject("missing_summary", "testlog-summary.json")
    report.write_bytes(summary)
    reject("missing_log", "testlog.ndjson")
    records.write_bytes(log)
    raw = lane.read_bytes()
    unpinned = json.loads(raw)
    del unpinned["formats_summary_digest"]
    lane.write_bytes(encode(unpinned))
    reject("missing_pin", "formats_summary_digest")
    lane.write_bytes(raw)
    for key in ("fmt_qty_1_v1", "fmt_testlog_1_v1", "kit_dispatch_v3"):
        wrong = json.loads(original)
        outputs = wrong["encoded_outputs"]
        outputs[key] = tl.blake3_bytes(key.encode())
        wrong["formats_output_digest"] = tl.blake3_bytes(tl.canonical_json(dict(sorted(outputs.items()))).encode())
        receipt.write_bytes(encode(wrong))
        reject(key, f"{key} disagrees with golden bytes")
    receipt.write_bytes(original[:-1] + b" \n")
    reject("receipt_bytes", "codec receipt mismatch")
    receipt.write_bytes(original)
    records.write_bytes((receipts / "L4-formats" / records.name).read_bytes())
    reject("log_swap", "codec summary or log mismatch")
    records.write_bytes(log)
    report.write_bytes(encode(dict(json.loads(summary), candidate_rev="c" * 40)))
    reject("stale", "codec summary or log mismatch")
    report.write_bytes(encode(dict(json.loads(summary), trace_digest=tl.blake3_bytes(b"other trace"))))
    reject("repin", "formats artifact differs")
    # Update the inner hash as well, so the verifier has to inspect the actual rows.
    for name, index, path, value, detail in (
        ("machine", 0, ("observed", "v", "determinism_lane", "v"), "x86_64-linux", "codec machine or profile mismatch"),
        ("lock", 0, ("inputs", "stack_lock"), tl.blake3_bytes(b"other lock"), "codec inputs mismatch"),
        ("duplicate", 4, ("step",), "crc32c.rfc3720_independent_oracle", "invalid codec step qty."),
        ("failed_probe", 5, ("exec", "exit"), 1, "invalid codec probe kit_dispatch"),
        ("missed", 7, ("decision",), "missed", "invalid codec step mutation.crc_bitflip"),
        ("smoke", 14, ("observed", "v", "cases", "v"), "0", "codec smoke counts mismatch"),
        ("counts", -1, ("observed", "pass"), "14", "codec terminal counts mismatch"),
    ):
        rows = [json.loads(line) for line in log.splitlines()]
        target = rows[index]
        for part in path[:-1]:
            target = target[part]
        assert target[path[-1]] != value
        target[path[-1]] = value
        changed = b"".join(map(encode, rows))
        records.write_bytes(changed)
        report.write_bytes(encode(dict(json.loads(summary), log_digest=tl.blake3_bytes(changed))))
        reject(name, detail)
    records.write_bytes(log)
    report.write_bytes(summary)


def check_archive_layout(receipts: Path, inputs: dict) -> None:
    """Round-trip all four fixture archives into a single collision-free inventory."""
    started = time.monotonic_ns()
    # Read just the reviewed member list. Never execute the build script here.
    driver = Path(driver_path).read_text(encoding="utf-8").replace("\\\n", "")
    command, = [shlex.split(line) for line in driver.splitlines() if line.startswith("tar -czf ")]
    members = command[5:]
    expected = {file.relative_to(receipts).as_posix(): file.read_bytes()
                for lane, _, _ in LANES for file in receipts.glob(f"{lane}*/**/*") if file.is_file()}
    for lane, _, _ in LANES:
        for suffix in (".json", "-checks.kv"):
            expected[lane + suffix] = (receipts / (lane + suffix)).read_bytes()
    recovered = {}
    collisions = []
    safe = (command[:5] == ["tar", "-czf", "$products/$lane-ci-receipts.tar.gz", "-C", "$receipts"]
            and all(name.startswith("$lane") and "/" not in name for name in members))
    if safe:
        for lane, _, _ in LANES:
            stream = io.BytesIO()
            with tarfile.open(fileobj=stream, mode="w:gz") as archive:
                for template in members:
                    name = template.replace("$lane", lane)
                    archive.add(receipts / name, arcname=name)
            stream.seek(0)
            with tarfile.open(fileobj=stream, mode="r:gz") as archive:
                for item in archive:
                    if item.isfile():
                        if item.name in recovered:
                            collisions.append(item.name)
                        recovered[item.name] = archive.extractfile(item).read()
    passed = safe and recovered == expected and not collisions
    writer.emit(step="aggregate.lane_archives", inputs=inputs,
                expected={**tl.capture_typed_value({"files": len(expected), "collisions": [], "identical": True}),
                          "src": "spec:BD-008/native-archives"},
                observed=tl.capture_typed_value({"files": len(recovered), "collisions": collisions,
                                                 "identical": recovered == expected}),
                cmp_op="eq", verdict="PASS" if passed else "FAIL", decision="accepted" if passed else "refused",
                reason=None if passed else "native lane archives lost or overwrote evidence", refusal=None,
                fault=None, exec_rec=None, elapsed_ms=(time.monotonic_ns() - started) / 1_000_000,
                gate=GATE, stage=STAGE)


def check_dsr_manifest_binding(workdir: Path) -> None:
    checkout = workdir / "candidate-fixture"
    receipts = workdir / "synthetic-receipts"
    candidate, corpus_digest = qualification_checkout(checkout)
    fixture_ka_pin = tl.blake3_file(str(checkout / KA_PATH))
    assert fixture_ka_pin != ka_mf_digest and FIXTURE_KA_B3 != KA_SUB_12_OUT_DIGEST
    assert tl.blake3_bytes(FIXTURE_ORDERED) == FIXTURE_KA_B3
    assert hashlib.sha256(FIXTURE_ORDERED).hexdigest() == FIXTURE_KA_SHA
    run_step(
        step="aggregate.dsr_fixture_profiles_active", argv=["profile-activation"], cwd=str(checkout),
        expect_rc=0, expected_src="BD-008/dsr-synthetic-qualification-fixture",
        inputs={"bin:xtask": bin_digest, "profiles": tl.blake3_file(str(checkout / "registries/build_profiles.toml")),
                "fixture_checkout": tl.blake3_bytes(candidate.encode()), "profile_digest_pin": QUALIFYING_PROFILE_DIGEST},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("manifest_digest") == QUALIFYING_PROFILE_DIGEST
            and [(row.get("profile_id"), row.get("verdict")) for row in p.get("profiles", [])]
            == [(name, "ACTIVE") for name in QUALIFYING_PROFILES],
            f"fixture profiles must be active with manifest digest {QUALIFYING_PROFILE_DIGEST}: {p}",
        ),
    )
    plan_digest = tl.blake3_file(str(checkout / "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"))
    lock = tl.blake3_file(str(checkout / "franken-stack.lock"))
    exact = tl.blake3_bytes((
        f"fpline.ci.exact/1\nrev={candidate}\nplan={plan_digest}\nlock={lock}\ntoolchain=nightly-2026-08-31\n"
        f"profiles={','.join(QUALIFYING_PROFILES)}\nlanes={lanes_digest}\nrulings={rulings_digest}\n"
    ).encode())
    bitwise = tl.blake3_bytes((
        f"fpline.ci.bitwise_portable/2\nexact={exact}\nka_sub_12_output={FIXTURE_KA_B3}\n"
    ).encode())
    profile_reports = qualifying_profile_reports(QUALIFYING_PROFILE_DIGEST, lock)
    profile_evidence = {
        "activation_history": "current_workspace_snapshot_only", "profiles_digest": QUALIFYING_PROFILE_DIGEST,
        "inactive_profiles": {}, "gate_digests": {gate: tl.blake3_bytes(raw) for gate, raw in profile_reports.items()},
    }
    native_checks = ["cargo-deny-pin", "foundation-contract-tests", "check-security", "workspace-clippy",
                     "fuzz-compile", "core-determinism-tests", "formats-tests", "xtask-tests"]
    inputs = dict(base_inputs, fixture_ka_manifest=fixture_ka_pin, fixture_ka_ordered=FIXTURE_KA_B3)
    runs = {}
    digest_by_lane = {}
    core = {}
    codec = {}
    manifest_pin = tl.blake3_file(str(checkout / "fixtures/golden/formats/manifest.json"))
    outputs = codec_outputs(checkout)
    output_pin = tl.blake3_bytes(tl.canonical_json(dict(sorted(outputs.items()))).encode())
    assert output_pin != FORMATS_OUT_DIGEST
    inputs.update(formats_manifest=manifest_pin, formats_output=output_pin)
    for mode, run_id in [("debug", "9462bd5b-10d8-44d1-a918-121868bf8ef1"), ("release", "c30b0499-55f2-4283-9ec3-cbe7a169b900")]:
        tool = f"franken_pipelines-ci-{mode}"
        manifest = {
            "schema_version": "1.0.0", "tool": tool, "run_id": run_id, "source": {"git_sha": candidate},
            "status": "success", "summary": {"total": 2, "success": 2, "failed": 0},
            "build_environments": [], "artifacts": [],
        }
        state = {"tool": tool, "run_id": run_id, "git_sha": candidate, "status": "completed",
                 "context": {"repo_config_sha256": DSR_RECIPE_SHA256[mode]}, "target_statuses": {}}
        for lane_id, target, lane_mode in LANES:
            if lane_mode != mode:
                continue
            is_linux = target == LANES[0][1]
            platform_name, host = ("linux/amd64", "trj") if is_linux else ("darwin/arm64", "mmini")
            lane = {
                "schema": "fpline.ci_lane_receipt/1", "receipt_kind": "lane", "evidence_class": "live_ci",
                "lane_id": lane_id, "target": target, "mode": mode, "toolchain": "nightly-2026-08-31",
                "candidate_rev": candidate, "plan_rev": plan_digest, "stack_lock_digest": lock,
                "declared_profiles": QUALIFYING_PROFILES, "resolved_profiles": QUALIFYING_PROFILES,
                "runner_operator": "owner", "runner_model_family": "claude", "covered_build": True,
                "roster_admitted": True, "roster_digest": roster_digest, "results_provenance": "dsr_reported",
                "dsr_config_digest": dsr_inputs[f"dsr_{mode}"], "checks": dict.fromkeys(REQUIRED_14_CHECKS + native_checks, "PASS"),
                "profile_receipts": profile_evidence, "exact_digest": exact, "bitwise_portable_digest": bitwise,
                "formats_output_digest": output_pin, "verdict": "PASS", "diagnostic": None,
            }
            gate_dir = receipts / f"{lane_id}-profile-gates"
            gate_dir.mkdir(parents=True)
            for gate, report in profile_reports.items():
                (gate_dir / f"{gate}.json").write_bytes(report)
            formats_dir = receipts / f"{lane_id}-formats"
            formats_dir.mkdir()
            formats_receipt = {key: lane[key] for key in ("candidate_rev", "stack_lock_digest", "toolchain", "lane_id", "target", "mode", "verdict", "formats_output_digest")}
            formats_receipt.update(schema="fpline.bd013_lane_receipt/2", corpus_digest=corpus_digest,
                                   crc32c_check="0xe3069283", crc32c_iscsi_read10="0xd9963a56",
                                   lane_machine="x86_64-linux" if is_linux else "aarch64-darwin",
                                   encoded_outputs=outputs)
            (formats_dir / "receipt.json").write_text(tl.canonical_json(formats_receipt) + "\n", encoding="utf-8")
            summary, log = codec_fixture(workdir / f"{lane_id}-codec.ndjson", formats_receipt, manifest_pin)
            codec[lane_id] = (summary, log)
            lane["formats_summary_digest"] = tl.blake3_bytes(summary)
            if lane_id != "L3":
                (formats_dir / "testlog-summary.json").write_bytes(summary)
                (formats_dir / "testlog.ndjson").write_bytes(log)
            core_dir = receipts / f"{lane_id}-bd012"
            core[lane_id] = core_fixture(core_dir, lane, fixture_ka_pin)
            lane["core_summary_digest"] = tl.blake3_bytes(core[lane_id])
            if lane_id != "L3":
                (core_dir / "summary.json").write_bytes(core[lane_id])
            lane_path = receipts / f"{lane_id}.json"
            raw = tl.canonical_json(lane).encode()
            lane_path.write_bytes(raw)
            digest = hashlib.sha256(raw).hexdigest()
            digest_by_lane[lane_id] = (mode, digest)
            inputs[f"lane:{lane_id}"] = tl.blake3_bytes(raw)
            native = {"host": host, "method": "native", "target_triple": target}
            artifact = {"sha256": digest, "size_bytes": len(raw)}
            manifest["build_environments"].append({**native, "target": platform_name})
            manifest["artifacts"].append({**artifact, "name": lane_path.name, "target": platform_name, "target_triple": target})
            collected = {**artifact, "path": str(lane_path)}
            state["target_statuses"][platform_name] = {"status": "completed", "host": host, "result": {
                **native, "platform": platform_name, "status": "success", "exit_code": 0,
                "additional_artifacts": [dict(collected)], "resume_artifacts": [dict(collected)],
            }}
        directory = receipts / "dsr" / mode
        directory.mkdir(parents=True)
        runs[mode] = (directory, manifest, state)
    release_dir, release_manifest, release_state = runs["release"]
    (release_dir / "manifest.json").write_text(tl.canonical_json(release_manifest), encoding="utf-8")
    (release_dir / "state.json").write_text(tl.canonical_json(release_state), encoding="utf-8")
    evidence, manifest, state = runs["debug"]
    manifest_path, state_path = evidence / "manifest.json", evidence / "state.json"
    argv = ["check-ci", "--root", str(checkout), "--aggregate-receipts", str(receipts), "--require-live",
            "--candidate-rev", candidate, "--plan-lint-result", "success", "--json"]

    lane_ids = [lane_id for lane_id, _, _ in LANES]

    def documents():
        return {f"{mode}:{name}": tl.blake3_file(str(path))
                for mode, (directory, _, _) in runs.items()
                for name in ("manifest.json", "state.json") if (path := directory / name).is_file()}

    def case(name, trial, diagnostic, text, missing_bindings):
        remaining = set(lane_ids) - set(missing_bindings)

        def verify(_stdout, _stderr, payload):
            payload = payload or {}
            errors = payload.get("diagnostics", [])
            return (
                payload.get("qualified") is False and payload.get("verdict") == "FAIL"
                and payload.get("lanes_present") == lane_ids and payload.get("lanes_missing") == []
                and set(payload.get("dsr_run_evidence", {})) == remaining
                and len(errors) == 2 and any(error.startswith("ci_dsr_manifest_required:") for error in errors)
                and any(diagnostic in error and text in error for error in errors),
                f"expected only {diagnostic} and the resulting missing bindings {missing_bindings}: {payload}",
            )

        run_step(step=name, argv=argv, inputs={**inputs, **documents()}, expect_rc=1, expected_src="BD-008/dsr-run-binding",
                 fault={"class": "dsr_run_evidence", "library": fixtures_mf_digest, "trial": trial,
                        "control": "check-ci::aggregate-receipts"}, extra_check=verify)

    missing_debug = ("L1", "L3")
    core_path = receipts / "L3-bd012" / "summary.json"
    core_log = core_path.with_name("testlog.ndjson")
    clean_log = core_log.read_bytes()
    original = json.loads(core["L3"])
    bad_probe = dict(json.loads(original["lane_receipt"]), ka_sub_12_output_blake3=tl.blake3_bytes(b"wrong KA"))
    ordered = core_path.with_name("ka-sub-12.bin")
    trace = core_path.with_name("ka-sub-12.txt")
    checks = receipts / "L3-checks.kv"

    def reject_core(case_id, trial, detail, root=checkout):
        files = dict(core_log=core_log, core_summary=core_path, rerun=trace, ordered=ordered, checks=checks)
        control_inputs = {**inputs, **{key: tl.blake3_file(str(path)) for key, path in files.items() if path.exists()}}
        control_inputs["candidate_ka"] = tl.blake3_file(str(root / KA_PATH))
        run_step(step=f"mutation.dsr_core_{case_id}",
                 argv=["check-ci", "--root", str(root), "--validate-receipt", str(receipts / "L3.json"), "--json"],
                 inputs=control_inputs, expect_rc=1, expected_src="BD-008/dsr-core-binding",
                 fault={"class": "dsr_core_evidence", "library": fixtures_mf_digest, "trial": trial,
                        "control": "check-ci::validate-receipt"},
                 extra_check=lambda _o, _e, p, expected=detail: (
                     any(d.startswith("ci_core_evidence ") and expected in d for d in (p or {}).get("diagnostics", [])),
                     f"expected L3 core rejection for {expected}: {p}"))

    reject_core("missing", 42, "summary.json")
    core_path.write_bytes(core["L3"])
    reject_core("missing_output", 43, "ka-sub-12.bin")
    ordered.write_bytes(FIXTURE_ORDERED)
    reject_core("wrong_golden", 44, "ka_sub_12_output_blake3 mismatch", Path(REPO_ROOT))
    transcript = trace.read_bytes()
    for trial, (case_id, path, altered, detail) in enumerate([
        ("stale", core_path, tl.canonical_json(dict(original, candidate_rev="0" * 40)).encode(), "candidate_rev mismatch"),
        ("log_swap", core_log, (receipts / "L1-bd012" / "testlog.ndjson").read_bytes(), "log_digest mismatch"),
        ("ka_drift", core_path, tl.canonical_json(dict(original, lane_receipt=tl.canonical_json(bad_probe) + "\n")).encode(),
         "ka_sub_12_output_blake3 mismatch"),
        ("repin", core_path, tl.canonical_json(dict(original, trace_digest=tl.blake3_bytes(b"different trace"))).encode(),
         "summary digest mismatch"),
        ("checks_swap", checks, (receipts / "L1-checks.kv").read_bytes(), "checks lane or candidate mismatch"),
        ("checks_fail", checks, checks.read_bytes().replace(b"xtask-tests=PASS", b"xtask-tests=FAIL"), "retained checks disagree"),
        ("trace_swap", trace, (receipts / "L4-bd012" / trace.name).read_bytes(), "rerun lane or candidate mismatch"),
        ("trace_duplicate", trace, transcript * 2, "multiple KA rerun results"),
        ("trace_mpfr", trace, transcript.replace(b'"mpfr_within_bound":true', b'"mpfr_within_bound":false'), "unqualified KA rerun"),
        ("trace_sha", trace, transcript.replace(FIXTURE_KA_SHA.encode(), b"0" * 64), "output_sha256 mismatch"),
        ("ordered_short", ordered, FIXTURE_ORDERED[:-9], "incomplete or unqualified KA rerun"),
        ("ordered_swap", ordered, FIXTURE_ORDERED[9:18] + FIXTURE_ORDERED[:9] + FIXTURE_ORDERED[18:],
         "ordered KA output digest mismatch"),
    ], 45):
        clean = path.read_bytes()
        assert clean != altered, case_id
        path.write_bytes(altered)
        reject_core(case_id, trial, detail)
        path.write_bytes(clean)
    check_codec_binding(checkout, receipts, inputs, *codec["L3"])
    check_archive_layout(receipts, inputs)
    case("negative.missing_dsr_run_manifest", 31, "ci_dsr_manifest_read", "manifest.json", missing_debug)
    manifest_path.write_text(tl.canonical_json(manifest), encoding="utf-8")
    case("negative.missing_dsr_run_state", 32, "ci_dsr_manifest_read", "state.json", missing_debug)
    state_path.write_text(tl.canonical_json(state), encoding="utf-8")
    expected_runs = {
        mode: {
            "run_id": recipe_manifest["run_id"], "repo_config_sha256": f"sha256:{DSR_RECIPE_SHA256[mode]}",
            "manifest_sha256": f"sha256:{hashlib.sha256((directory / 'manifest.json').read_bytes()).hexdigest()}",
            "state_sha256": f"sha256:{hashlib.sha256((directory / 'state.json').read_bytes()).hexdigest()}",
        }
        for mode, (directory, recipe_manifest, _) in runs.items()
    }
    expected = {lane_id: {**expected_runs[mode], "lane_receipt_sha256": f"sha256:{digest}"}
                for lane_id, (mode, digest) in digest_by_lane.items()}
    run_step(
        step="aggregate.dsr_manifest_binds_lane", argv=argv, expect_rc=0,
        inputs={**inputs, **documents()}, expected_src="BD-008/dsr-synthetic-four-lane-qualification",
        extra_check=lambda _o, _e, p: (
            (p or {}).get("qualified") is True and p.get("verdict") == "PASS"
            and p.get("lanes_present") == lane_ids and p.get("lanes_missing") == [] and p.get("diagnostics") == []
            and p.get("dsr_run_evidence") == expected,
            f"expected a qualifying aggregate with exact bindings for all four fixture lanes: {p}",
        ),
    )

    core_log.write_bytes((receipts / "L4-bd012" / "testlog.ndjson").read_bytes())
    run_step(step="mutation.dsr_core_blocks_aggregate", argv=argv, expect_rc=1,
             inputs={**inputs, **documents(), "core_log": tl.blake3_file(str(core_log))},
             expected_src="BD-008/dsr-core-binding",
             fault={"class": "dsr_core_evidence", "library": fixtures_mf_digest, "trial": 57,
                    "control": "check-ci::aggregate-receipts"},
             extra_check=lambda _o, _e, p: (
                 (p or {}).get("qualified") is False and p.get("verdict") == "FAIL"
                 and p.get("lanes_missing") == ["L3"]
                 and any(d.startswith("ci_core_evidence ") and "log_digest mismatch" in d for d in p.get("diagnostics", [])),
                 f"expected swapped L3 log to disqualify aggregate: {p}"))
    core_log.write_bytes(clean_log)

    codec_log = receipts / "L3-formats" / "testlog.ndjson"
    codec_log.write_bytes(codec["L4"][1])
    run_step(step="mutation.dsr_formats_blocks_aggregate", argv=argv, expect_rc=1,
             inputs={**inputs, **documents(), "codec_log": tl.blake3_file(str(codec_log))},
             expected_src="BD-008/dsr-codec-binding",
             fault={"class": "dsr_formats_evidence", "library": fixtures_mf_digest, "trial": 75,
                    "control": "check-ci::aggregate-receipts"},
             extra_check=lambda _o, _e, p: (
                 (p or {}).get("qualified") is False and p.get("verdict") == "FAIL"
                 and p.get("lanes_missing") == ["L3"]
                 and any(d.startswith("ci_formats_receipt ") and "codec summary or log mismatch" in d
                         for d in p.get("diagnostics", [])),
                 f"expected swapped L3 codec log to disqualify aggregate: {p}"))
    codec_log.write_bytes(codec["L3"][1])

    linux_env, darwin_env = manifest["build_environments"]
    linux_artifact, darwin_artifact = manifest["artifacts"]
    missing_l1 = ("L1",)
    for name, trial, key, wrong, detail, missing in [
        ("candidate", 33, "source", {"git_sha": "b" * 40}, "requested candidate", missing_debug),
        ("run_id", 34, "run_id", "2ceccbd0-65a9-46bd-a3b6-159265ed5489", "same expected DSR run", missing_debug),
        ("host", 35, "build_environments", [{**linux_env, "host": "ts1"}, darwin_env], "target and host", missing_l1),
        ("receipt", 36, "artifacts", [{**linux_artifact, "sha256": "0" * 64}, darwin_artifact], "exact lane JSON artifact", missing_l1),
    ]:
        manifest_path.write_text(tl.canonical_json({**manifest, key: wrong}), encoding="utf-8")
        case(f"mutation.dsr_manifest_{name}_mismatch", trial, "ci_dsr_manifest_", detail, missing)
    manifest_path.write_text(tl.canonical_json(manifest), encoding="utf-8")
    wrong_state = copy.deepcopy(state)
    wrong_state["context"]["repo_config_sha256"] = "0" * 64
    state_path.write_text(tl.canonical_json(wrong_state), encoding="utf-8")
    case("mutation.dsr_recipe_hash_mismatch", 37, "ci_dsr_manifest_binding", "installed recipe SHA-256", missing_debug)
    wrong_state = copy.deepcopy(state)
    wrong_state["target_statuses"]["linux/amd64"]["result"]["exit_code"] = 1
    state_path.write_text(tl.canonical_json(wrong_state), encoding="utf-8")
    case("mutation.dsr_target_failed", 38, "ci_dsr_manifest_lane", "successful native target", missing_l1)
    for name, inventory, trial in [("worker_collection", "additional_artifacts", 40), ("frozen_inventory", "resume_artifacts", 41)]:
        wrong_state = copy.deepcopy(state)
        wrong_state["target_statuses"]["linux/amd64"]["result"][inventory][0]["sha256"] = "0" * 64
        state_path.write_text(tl.canonical_json(wrong_state), encoding="utf-8")
        case(f"mutation.dsr_{name}_sha_mismatch", trial, "ci_dsr_manifest_lane (L1)",
             "completed worker did not retain the exact lane JSON artifact", missing_l1)


def check_dsr_snapshot_guard(workdir: Path) -> None:
    """dsr copies a checkout without .beads and *.log. The lane must accept that, and nothing else, as the candidate."""
    started = time.monotonic_ns()
    source = workdir / "source"
    files = {".gitignore": "target/\n", ".beads/issues.jsonl": "{}\n", "planning/run.log": "kept\n", "top.log": "kept\n",
             "src/input.rs": "// input\n"}
    for name, text in files.items():
        (source / name).parent.mkdir(parents=True, exist_ok=True)
        (source / name).write_text(text, encoding="utf-8")
    driver = source / "tests" / "ci" / "bd-008-lane.sh"
    driver.parent.mkdir(parents=True)
    shutil.copyfile(driver_path, driver)
    left_out = [".beads/issues.jsonl", "planning/run.log", "top.log"]
    _, env = init_fixture_checkout(source, [*files, "tests/ci/bd-008-lane.sh"])
    bin_dir = workdir / "bin"
    bin_dir.mkdir()
    trace = workdir / "bootstrap-attempts"
    target = {("Linux", "x86_64"): LANES[0][1], ("Darwin", "arm64"): LANES[2][1]}[(platform.system(), platform.machine())]
    env.pop("DSR_TARGET_TRIPLE", None)
    env.update(BD008_TEST_TRACE=str(trace), PATH=f"{bin_dir}{os.pathsep}{env['PATH']}",
               CARGO_BUILD_TARGET=target, CARGO_TARGET_DIR="target")
    # Under dsr's private CARGO_HOME the real rustup installs the toolchain, then fails on its self-update.
    for tool, ending in (("rustup", 'case " $* " in *" --no-self-update "*) exit 0 ;; esac\nexit 1'), ("cargo", "exit 73")):
        sentinel = bin_dir / tool
        sentinel.write_text(f'#!/bin/sh\nprintf "%s\\n" {tool} >> "$BD008_TEST_TRACE"\n{ending}\n', encoding="utf-8")
        sentinel.chmod(0o700)

    def lane(name: str, *, dsr: bool = True, missing: tuple = (), changed: str | None = None):
        # Each case is its own snapshot: everything but the files dsr leaves out, with the source's Git data.
        snapshot = workdir / name
        shutil.copytree(source, snapshot, ignore=shutil.ignore_patterns(".beads", "*.log"))
        for path in missing:
            (snapshot / path).unlink()
        if changed:
            (snapshot / changed).parent.mkdir(parents=True, exist_ok=True)
            (snapshot / changed).write_text("changed\n", encoding="utf-8")
        trace.write_text("", encoding="utf-8")
        run = subprocess.run(["bash", "tests/ci/bd-008-lane.sh", target, "debug", "owner", "claude"], cwd=snapshot,
                             env={**env, **({"DSR_TARGET_TRIPLE": target} if dsr else {})}, capture_output=True, text=True, timeout=15)
        reached = trace.read_text(encoding="utf-8") == "rustup\ncargo\n" and run.returncode == 73
        refused = (trace.read_text(encoding="utf-8") == "" and run.returncode == 1
                   and "clean checkout with no untracked build inputs" in run.stderr)
        return snapshot, "reached_cargo" if reached else "refused" if refused else f"rc={run.returncode} {run.stderr[-200:]}"

    whole, accepted = lane("whole")
    restored = all((whole / name).is_file() and (whole / name).read_text(encoding="utf-8") == files[name] for name in left_out)
    edited, edited_result = lane("edited", changed=".beads/issues.jsonl")
    expected = {"snapshot": "reached_cargo", "left_out_files_restored": True, "outside_dsr": "refused",
                "source_file_missing": "refused", "left_out_file_changed": "refused", "changed_file_kept": "changed\n"}
    observed = {"snapshot": accepted, "left_out_files_restored": restored, "outside_dsr": lane("outside", dsr=False)[1],
                "source_file_missing": lane("missing", missing=("src/input.rs",))[1], "left_out_file_changed": edited_result,
                "changed_file_kept": (edited / ".beads/issues.jsonl").read_text(encoding="utf-8")}
    ok = observed == expected
    writer.emit(step="mutation.dsr_snapshot_left_out_files", inputs={"lane_driver": driver_digest},
                expected={**tl.capture_typed_value(expected), "src": "BD-008/dsr-snapshot-source-guard"},
                observed=tl.capture_typed_value(observed), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                decision="caught" if ok else "missed", reason=None if ok else "unexpected treatment of a dsr snapshot",
                refusal=None, fault={"class": "dsr_snapshot_left_out_files", "library": fixtures_mf_digest, "trial": 76,
                                     "control": "bd-008-lane.sh" if ok else "missed"},
                exec_rec=None, elapsed_ms=(time.monotonic_ns() - started) / 1_000_000, gate=GATE, stage=STAGE)


def check_pre_bootstrap_guard(workdir: Path) -> None:
    started = time.monotonic_ns()
    checkout = workdir / "fixture"
    driver = checkout / "tests" / "ci" / "bd-008-lane.sh"
    driver.parent.mkdir(parents=True)
    shutil.copyfile(driver_path, driver)
    (checkout / ".gitignore").write_text("target/\n", encoding="utf-8")
    # Use an independent, tiny Git fixture and record the first attempted Cargo
    # call. The clean positive control must reach that call and stop there.
    _, env = init_fixture_checkout(checkout, [".gitignore", "tests/ci/bd-008-lane.sh"])
    bin_dir = workdir / "bin"
    bin_dir.mkdir()
    trace = workdir / "bootstrap-attempts"
    env.update(BD008_TEST_TRACE=str(trace), PATH=f"{bin_dir}{os.pathsep}{env['PATH']}")
    for tool, status in (("rustup", 0), ("cargo", 73)):
        sentinel = bin_dir / tool
        sentinel.write_text(f'#!/bin/sh\nprintf "%s\\n" {tool} >> "$BD008_TEST_TRACE"\nexit {status}\n', encoding="utf-8")
        sentinel.chmod(0o700)
    target = {("Linux", "x86_64"): LANES[0][1], ("Darwin", "arm64"): LANES[2][1]}[(platform.system(), platform.machine())]
    env["CARGO_BUILD_TARGET"] = target
    env["CARGO_TARGET_DIR"] = "target"
    argv = ["bash", str(driver), target, "debug", "owner", "claude"]
    clean = subprocess.run(argv, env=env, capture_output=True, text=True, timeout=15)
    clean_bootstrap = trace.read_text(encoding="utf-8") if trace.is_file() else ""
    cargo_config = checkout / ".cargo" / "config.toml"
    cargo_config.parent.mkdir()
    cargo_config.write_text("[build]\njobs = 1\n", encoding="utf-8")
    dirty = subprocess.run(argv, env=env, capture_output=True, text=True, timeout=15)
    after_dirty = trace.read_text(encoding="utf-8") if trace.is_file() else ""
    excludes = checkout / ".git" / "info" / "exclude"
    excludes.parent.mkdir(exist_ok=True)
    excludes.write_text(".cargo/config.toml\n", encoding="utf-8")
    ignored = subprocess.run(argv, env=env, capture_output=True, text=True, timeout=15)
    after_ignored = trace.read_text(encoding="utf-8") if trace.is_file() else ""
    diagnostic = "clean checkout with no untracked build inputs"
    expected = {"clean_reached_cargo": True, "untracked_refused_before_bootstrap": True, "ignored_refused_before_bootstrap": True}
    observed = {
        "clean_reached_cargo": clean.returncode == 73 and clean_bootstrap == "rustup\ncargo\n",
        "untracked_refused_before_bootstrap": dirty.returncode == 1 and diagnostic in dirty.stderr and after_dirty == clean_bootstrap,
        "ignored_refused_before_bootstrap": ignored.returncode == 1 and diagnostic in ignored.stderr and after_ignored == after_dirty,
    }
    ok = observed == expected
    writer.emit(step="mutation.untracked_inputs_block_cargo", inputs={"lane_driver": driver_digest},
                expected={**tl.capture_typed_value(expected), "src": "BD-008/pre-bootstrap-source-guard"},
                observed=tl.capture_typed_value(observed), cmp_op="eq", verdict="PASS" if ok else "FAIL",
                decision="caught" if ok else "missed", reason=None if ok else "unexpected pre-bootstrap behavior",
                refusal=None, fault={"class": "untracked_cargo_config", "library": fixtures_mf_digest, "trial": 39,
                                     "control": "bd-008-lane.sh" if ok else "missed"},
                exec_rec=None, elapsed_ms=(time.monotonic_ns() - started) / 1_000_000, gate=GATE, stage=STAGE)


tmpdir = tempfile.mkdtemp(prefix="fpline-bd008-")
try:
    check_dsr_manifest_binding(Path(tmpdir) / "dsr-binding")
    check_pre_bootstrap_guard(Path(tmpdir) / "pre-bootstrap")
    check_dsr_snapshot_guard(Path(tmpdir) / "dsr-snapshot")

    # 1. Live full verification: lanes, dsr inputs, all 10 ADRs, golden rulings, roster.
    observed_recipe_sha256 = {
        mode: hashlib.sha256(Path(fpath(f"docs/delivery/bd-008-dsr-{mode}.yaml")).read_bytes()).hexdigest()
        for mode in DSR_RECIPE_SHA256
    }
    run_step(
        step="verify.live_all",
        argv=["check-ci", "--verify-all", "--json"],
        inputs={**base_inputs, "golden_manifest": golden_mf_digest, "lead_rulings": rulings_digest},
        expect_rc=0,
        expected_src="BD-008/live-verify-all",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("verdict") == "PASS" and observed_recipe_sha256 == DSR_RECIPE_SHA256,
            f"verification verdict or recipe SHA-256 mismatch: {p}, {observed_recipe_sha256}",
        ),
    )

    # 2. Pinned fixture suite verification (21 BLAKE3-pinned fixtures).
    run_step(
        step="verify.fixtures_suite",
        argv=["check-ci", "--verify-fixtures", "data/fixtures/bd-008", "--json"],
        inputs={**base_inputs, "fixtures_manifest": fixtures_mf_digest},
        expect_rc=0,
        expected_src="BD-008/fixtures-manifest",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("pinned") == 21 and p.get("cases") == 21,
            f"unexpected fixture summary {p}",
        ),
    )

    # 3. Diff the 8 lead ADRs + naming ADR + ADR-RNG-01 against golden rulings.
    run_step(
        step="verify.adrs_against_golden",
        argv=["check-ci", "--check-adrs", "docs/adr", "--golden", "data/golden/bd-008", "--root", ".", "--json"],
        inputs={"bin:xtask": bin_digest, "golden_manifest": golden_mf_digest, "lead_rulings": rulings_digest},
        expect_rc=0,
        expected_src="BD-008/golden-lead-rulings",
        extra_check=lambda _o, _e, p: (isinstance(p, dict) and p.get("verdict") == "PASS", "adrs failed"),
    )

    # 4. Run all four tuples (L1-L4): repeatable BD-001 scaffold check + receipt emission & validation.
    green_dir = os.path.join(tmpdir, "green")
    os.makedirs(green_dir, exist_ok=True)
    checks_kv = os.path.join(tmpdir, "checks.kv")
    with open(checks_kv, "w", encoding="utf-8") as fh:
        fh.writelines(f"{chk}=PASS\n" for chk in REQUIRED_14_CHECKS)

    lane_receipts: dict[str, dict] = {}
    for lid, tgt, mode in LANES:
        run_step(
            step=f"lane.{lid.lower()}.scaffold",
            argv=["check-scaffold", "--allow-populated-lock", "--target", tgt, "--json"],
            inputs={"bin:xtask": bin_digest, "stack_lock": lock_digest, "profiles": profiles_digest},
            expect_rc=0,
            expected_src=f"BD-008/repeatable-scaffold/{lid}",
        )
        out_file = os.path.join(green_dir, f"{lid}.json")
        ok, parsed = run_step(
            step=f"lane.{lid.lower()}.emit_receipt",
            argv=[
                "check-ci", "--emit-receipt", out_file,
                "--lane", lid, "--target", tgt, "--mode", mode,
                "--lanes", "docs/delivery/lanes.toml",
                "--roster", "docs/delivery/roster.toml",
                "--profiles", "registries/build_profiles.toml",
                "--resolved-profiles", "m0,m0-kill-fsql",
                "--stack-lock", "franken-stack.lock",
                "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
                "--golden", "data/golden/bd-008",
                "--candidate-rev", cand_rev,
                "--runner-operator", "owner",
                "--runner-model-family", "gemini",
                "--declared-covered", "true",
                "--evidence-class", "local_synthetic",
                "--checks-file", checks_kv,
                "--ka-sub-12-digest", KA_SUB_12_OUT_DIGEST,
                "--formats-output-digest", FORMATS_OUT_DIGEST,
                "--verdict", "PASS",
                "--json",
            ],
            inputs={**base_inputs, "profiles": profiles_digest, "lead_rulings": rulings_digest},
            expect_rc=0,
            expected_src=f"BD-008/lane-receipt/{lid}",
            extra_check=lambda _o, _e, p, _lid=lid, _t=tgt, _m=mode: (
                isinstance(p, dict)
                and p.get("lane_id") == _lid
                and p.get("target") == _t
                and p.get("mode") == _m
                and p.get("toolchain") == "nightly-2026-08-31"
                and p.get("results_provenance") == "synthetic"
                and p.get("covered_build") is True
                and p.get("formats_output_digest") == FORMATS_OUT_DIGEST
                and p.get("verdict") == "PASS",
                f"bad receipt for {_lid}: {p}",
            ),
        )
        if ok and isinstance(parsed, dict):
            lane_receipts[lid] = parsed

    # 5. Aggregate all four green receipts and compare each digest independently.
    agg_out = os.path.join(green_dir, "aggregate.json")
    run_step(
        step="aggregate.four_green",
        argv=[
            "check-ci", "--aggregate-receipts", green_dir,
            "--lanes", "docs/delivery/lanes.toml",
            "--out", agg_out, "--json",
        ],
        inputs=base_inputs,
        expect_rc=0,
        expected_src="BD-008/bdf-010-aggregate-4-lanes",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict)
            and p.get("qualified") is True
            and p.get("verdict") == "PASS"
            and p.get("lanes_present") == ["L1", "L2", "L3", "L4"]
            and p.get("lanes_missing") == []
            and p.get("exact_digest") == lane_receipts.get("L1", {}).get("exact_digest")
            and p.get("bitwise_portable_digest") == lane_receipts.get("L1", {}).get("bitwise_portable_digest")
            and p.get("formats_output_digest") == FORMATS_OUT_DIGEST,
            f"aggregate mismatch: {p}",
        ),
    )

    # 6. Metamorphic: re-run L1 at same revision, lock & KA-SUB-12 digest -> identical digests.
    run_step(
        step="negative.live_aggregate_rejects_synthetic",
        argv=["check-ci", "--aggregate-receipts", green_dir, "--require-live", "--json"],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/live_aggregate",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("qualified") is False
            and any("ci_agg_live_required" in d for d in p.get("diagnostics", [])),
            "live aggregation must reject the same synthetic receipts that passed local validation",
        ),
    )
    run_step(
        step="negative.live_receipt_rejects_metadata_override",
        argv=[
            "check-ci", "--emit-receipt", os.path.join(tmpdir, "live-override.json"),
            "--evidence-class", "live_ci", "--metadata", "data/fixtures/bd-008/manifest.json", "--json",
        ],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/live_metadata",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and any("ci_live_metadata" in d for d in p.get("diagnostics", [])),
            "live receipt must reject a metadata override before validation or execution",
        ),
    )

    # Exercise the on-disk receipt protocol with explicitly constructed fixture bytes.
    evidence_dir = os.path.join(tmpdir, "layer-provenance-fixture")
    os.makedirs(evidence_dir)
    lane_path = os.path.join(evidence_dir, "L1.json")
    layers_path = os.path.join(evidence_dir, "L1-resolved-profiles.txt")
    profiles_bytes = b"m0,m0-kill-fsql\n"
    proof_digest = tl.blake3_bytes(profiles_bytes)
    control = {
        **lane_receipts.get("L1", {}),
        "candidate_rev": "1" * 40,
        "evidence_class": "live_ci",
        "results_provenance": "workflow_reported",
        "check_layers_receipt_digest": proof_digest,
    }
    with open(fpath("registries/fuzz_targets.toml"), "rb") as fh:
        (codec,) = (row for row in tomllib.load(fh)["target"] if row["target_id"] == "fpln_codec")
    formats_fixture = {
        **{key: control.get(key) for key in ("candidate_rev", "stack_lock_digest", "toolchain", "lane_id", "target", "mode")},
        "schema": "fpline.bd013_lane_receipt/2",
        "lane_machine": "x86_64-linux",
        "verdict": "PASS",
        "encoded_outputs": FORMATS_OUTPUTS_FIXTURE,
        "formats_output_digest": FORMATS_OUT_DIGEST,
        "corpus_digest": codec["corpus_digest"],
        "crc32c_check": "0xe3069283",
        "crc32c_iscsi_read10": "0xd9963a56",
    }
    formats_dir = os.path.join(evidence_dir, "L1-formats")
    os.makedirs(formats_dir)
    formats_path = os.path.join(formats_dir, "receipt.json")
    cases = [
        ("negative.workflow_reported_receipt_missing_file", control, b"", "ci_layers_receipt_read"),
        ("positive.workflow_reported_receipt_bound", control, profiles_bytes, None),
        ("negative.workflow_reported_receipt_no_provenance",
         {k: v for k, v in control.items() if k != "results_provenance"}, profiles_bytes, "ci_receipt_results_provenance"),
        ("negative.workflow_reported_receipt_no_binding",
         {k: v for k, v in control.items() if k != "check_layers_receipt_digest"}, profiles_bytes, "ci_layers_receipt_digest"),
        ("negative.workflow_reported_receipt_bad_binding",
         {**control, "check_layers_receipt_digest": tl.blake3_bytes(b"other evidence")}, profiles_bytes, "ci_layers_receipt_digest"),
        ("negative.workflow_reported_receipt_profile_drift",
         control, b"m0\n", "ci_layers_receipt_profiles"),
    ]
    receipt_cases = [(*case, formats_fixture) for case in cases]
    receipt_cases.append((
        "negative.workflow_reported_receipt_stale_formats_artifact", control, profiles_bytes,
        "candidate_rev does not match",
        {**formats_fixture, "candidate_rev": "2" * 40},
    ))
    for field, value in (
        ("corpus_digest", tl.blake3_bytes(b"another corpus")),
        ("crc32c_check", "0xe3069282"),
        ("crc32c_iscsi_read10", "0xd9963a55"),
    ):
        receipt_cases.append((
            f"negative.workflow_reported_receipt_formats_{field}", control, profiles_bytes,
            f"{field} does not match", {**formats_fixture, field: value},
        ))
    formats_digest_mismatch = (
        f"ci_formats_receipt ({formats_path}): formats output digest disagrees with the encoded output manifest"
    )
    receipt_cases.append((
        "negative.workflow_reported_receipt_formats_digest_mismatch", control, profiles_bytes,
        formats_digest_mismatch,
        {
            **formats_fixture,
            "formats_output_digest": tl.blake3_bytes(tl.canonical_json(FORMATS_OUTPUTS_FIXTURE).encode("utf-8")),
        },
    ))
    for name, fixture, layer_bytes, diag, formats_case in receipt_cases:
        with open(lane_path, "w", encoding="utf-8") as fh:
            json.dump(fixture, fh)
        with open(formats_path, "w", encoding="utf-8") as fh:
            fh.write(tl.canonical_json(formats_case) + "\n")
        fixture_inputs = {
            **base_inputs,
            "protocol_fixture": tl.blake3_file(lane_path),
            "formats_receipt_fixture": tl.blake3_file(formats_path),
        }
        if layer_bytes:
            with open(layers_path, "wb") as fh:
                fh.write(layer_bytes)
            fixture_inputs["profile_receipt_fixture"] = tl.blake3_file(layers_path)
        run_step(
            step=name,
            argv=["check-ci", "--validate-receipt", lane_path, "--json"],
            inputs=fixture_inputs,
            expect_rc=0 if diag is None else 1,
            expected_src="BD-008/workflow-reported-provenance/fixture",
            fault={
                "class": "formats_output_digest_mismatch",
                "control": "check-ci",
                "library": fixtures_mf_digest,
                "trial": 0,
            } if diag == formats_digest_mismatch else None,
            extra_check=lambda _o, _e, p, code=diag: (
                isinstance(p, dict) and (
                    p.get("verdict") == "PASS" if code is None
                    else p.get("diagnostics") == [code] if code == formats_digest_mismatch
                    else any(code in item for item in p.get("diagnostics", []))
                ),
                f"unexpected receipt fixture verdict: {p}",
            ),
        )

    # All four report digests and the lane agree on this forged missing package.
    # The standalone validator must still compare the claim to locked Cargo metadata.
    meta, _, _ = tl.run_binary("xtask", XTASK_BIN, bin_digest, ["profile-activation"], REPO_ROOT)
    metadata = json.loads(meta.stdout) if meta.stdout.strip() else {}
    manifest_digest = metadata.get("manifest_digest", tl.blake3_bytes(b"false-binary-smoke"))
    false_dir = os.path.join(tmpdir, "false-activation-protocol")
    false_gate_dir = os.path.join(false_dir, "L1-profile-gates")
    os.makedirs(false_gate_dir)
    fake_missing = {"missing_packages": ["fpline-core"], "missing_features": []}
    fake_digest = tl.blake3_bytes(json.dumps(fake_missing, sort_keys=True, separators=(",", ":")).encode())
    gate_digests = {}
    for gate in ("check-deps", "check-layers", "check-scope", "check-stack-lock"):
        id_key = "profile_id" if gate in {"check-deps", "check-stack-lock"} else "profile"
        fields = ({"mode": "live_profiles", "manifest_digest": manifest_digest} if gate == "check-deps"
                  else {"evidence_class": "live", "profiles_digest": manifest_digest})
        report = {
            "check": gate, **fields, "verdict": "NOT-ACTIVE",
            "activation_history": "current_workspace_snapshot_only",
            "profiles": [{id_key: name, "verdict": "NOT-ACTIVE", "activation": fake_missing,
                          "activation_digest": fake_digest} for name in ("m0", "m0-kill-fsql")],
        }
        if gate == "check-stack-lock":
            report["pins"] = {"verdict": "PASS"}
        gate_path = os.path.join(false_gate_dir, gate + ".json")
        with open(gate_path, "w", encoding="utf-8") as fh:
            json.dump(report, fh)
        gate_digests[gate] = tl.blake3_file(gate_path)
    false_lane = {k: v for k, v in control.items() if k != "check_layers_receipt_digest"}
    false_lane.update(
        verdict="FAIL", resolved_profiles=[], exact_digest=None, bitwise_portable_digest=None,
        formats_output_digest=None,
        checks={**false_lane.get("checks", {}), **dict.fromkeys(gate_digests, "NOT-ACTIVE"),
                "check-claims": "FAIL"},
        profile_receipts={"activation_history": "current_workspace_snapshot_only", "profiles_digest": manifest_digest,
                          "inactive_profiles": dict.fromkeys(("m0", "m0-kill-fsql"), fake_missing),
                          "gate_digests": gate_digests},
    )
    false_lane_path = os.path.join(false_dir, "L1.json")
    with open(false_lane_path, "w", encoding="utf-8") as fh:
        json.dump(false_lane, fh)
    run_step(
        step="negative.standalone_receipt_refuses_false_activation",
        argv=["check-ci", "--validate-receipt", false_lane_path, "--json"],
        inputs={**base_inputs, "lane_fixture": tl.blake3_file(false_lane_path), **gate_digests},
        expect_rc=1,
        expected_src="BD-008/profile-activation/protocol-fixture",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and any("disagree with locked Cargo workspace metadata" in d for d in p.get("diagnostics", [])),
            f"standalone validator did not independently reject false activation: {p}",
        ),
    )

    no_lanes = os.path.join(tmpdir, "missing-workflow-receipts")
    os.makedirs(no_lanes)
    run_step(
        step="negative.upstream_failure_still_emits_aggregate",
        argv=["check-ci", "--aggregate-receipts", no_lanes, "--require-live",
              "--lane-job-result", "failure", "--plan-lint-result", "failure", "--json"],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/failed-workflow/protocol-fixture",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("verdict") == "FAIL" and p.get("qualified") is False
            and p.get("lanes_missing") == ["L1", "L2", "L3", "L4"]
            and any("lane matrix reported" in d for d in p.get("diagnostics", []))
            and any("plan_lint reported" in d for d in p.get("diagnostics", [])),
            f"failed prerequisites were not recorded in an aggregate: {p}",
        ),
    )

    rerun_l1 = os.path.join(tmpdir, "rerun_L1.json")
    run_step(
        step="metamorphic.rerun_same_digests",
        argv=[
            "check-ci", "--emit-receipt", rerun_l1,
            "--lane", "L1", "--target", "x86_64-unknown-linux-gnu", "--mode", "debug",
            "--lanes", "docs/delivery/lanes.toml", "--roster", "docs/delivery/roster.toml",
            "--profiles", "registries/build_profiles.toml", "--resolved-profiles", "m0,m0-kill-fsql",
            "--stack-lock", "franken-stack.lock", "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
            "--golden", "data/golden/bd-008", "--candidate-rev", cand_rev,
            "--runner-operator", "owner", "--runner-model-family", "gemini",
            "--declared-covered", "true", "--evidence-class", "local_synthetic",
            "--checks-file", checks_kv, "--ka-sub-12-digest", KA_SUB_12_OUT_DIGEST,
            "--formats-output-digest", FORMATS_OUT_DIGEST,
            "--verdict", "PASS", "--json",
        ],
        inputs=base_inputs,
        expect_rc=0,
        expected_src="BD-008/metamorphic-rerun-determinism",
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict)
            and p.get("exact_digest") == lane_receipts.get("L1", {}).get("exact_digest")
            and p.get("bitwise_portable_digest") == lane_receipts.get("L1", {}).get("bitwise_portable_digest")
            and p.get("formats_output_digest") == FORMATS_OUT_DIGEST,
            "re-run digests drifted",
        ),
    )

    # 7. Metamorphic: reordered matrix preserves lane coverage and identity.
    reordered_dig = tl.blake3_file(fpath("data/fixtures/bd-008/lanes_reordered.toml"))
    run_step(
        step="metamorphic.matrix_reordered",
        argv=[
            "check-ci", "--check-matrix", "data/fixtures/bd-008/lanes_reordered.toml",
            "--json",
        ],
        inputs={"bin:xtask": bin_digest, "lanes_reordered": reordered_dig, **dsr_inputs},
        expect_rc=0,
        expected_src="BD-008/metamorphic-reorder",
    )

    # 8. Negative / mutation steps (all CI diagnostics, zero product refusal codes).
    # 8a. Seeded check failure on L3 must propagate to a FAIL aggregate.
    seeded_l3_dir = os.path.join(tmpdir, "seeded_l3")
    shutil.copytree(green_dir, seeded_l3_dir)
    agg_drop = os.path.join(seeded_l3_dir, "aggregate.json")
    if os.path.exists(agg_drop):
        os.remove(agg_drop)
    l3_fail_kv = os.path.join(tmpdir, "l3_fail.kv")
    with open(l3_fail_kv, "w", encoding="utf-8") as fh:
        for chk in REQUIRED_14_CHECKS:
            fh.write(f"{chk}={'FAIL' if chk == 'check-names' else 'PASS'}\n")
    run_step(
        step="mutation.seed_l3_emit",
        argv=[
            "check-ci", "--emit-receipt", os.path.join(seeded_l3_dir, "L3.json"),
            "--lane", "L3", "--target", "aarch64-apple-darwin", "--mode", "debug",
            "--lanes", "docs/delivery/lanes.toml", "--roster", "docs/delivery/roster.toml",
            "--profiles", "registries/build_profiles.toml", "--resolved-profiles", "m0,m0-kill-fsql",
            "--stack-lock", "franken-stack.lock", "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
            "--golden", "data/golden/bd-008", "--candidate-rev", cand_rev,
            "--runner-operator", "owner", "--runner-model-family", "gemini",
            "--declared-covered", "true", "--evidence-class", "local_synthetic",
            "--checks-file", l3_fail_kv, "--ka-sub-12-digest", KA_SUB_12_OUT_DIGEST,
            "--formats-output-digest", FORMATS_OUT_DIGEST,
            "--verdict", "FAIL", "--diagnostic", "seeded_l3_check_failure", "--json",
        ],
        inputs=base_inputs,
        expect_rc=0,
        expected_src="BD-008/seeded-l3-fail-receipt",
        fault={"class": "seeded_lane_check_failure", "library": fixtures_mf_digest, "trial": 1, "control": "check-ci::emit-receipt"},
        extra_check=lambda _o, _e, p: (isinstance(p, dict) and p.get("verdict") == "FAIL", "L3 receipt must be FAIL"),
    )
    run_step(
        step="mutation.seed_l3_blocks_aggregate",
        argv=["check-ci", "--aggregate-receipts", seeded_l3_dir, "--lanes", "docs/delivery/lanes.toml", "--json"],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/seeded-l3-blocks-aggregate",
        fault={"class": "seeded_lane_check_failure", "library": fixtures_mf_digest, "trial": 2, "control": "check-ci::aggregate-receipts"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("qualified") is False and p.get("verdict") == "FAIL"
            and any("ci_agg_lane_failed" in d for d in p.get("diagnostics", [])),
            f"seeded L3 failure did not block aggregate: {p}",
        ),
    )

    # 8b. Missing L4 (aarch64-apple-darwin release) disqualifies aggregate.
    missing_l4_dir = os.path.join(tmpdir, "missing_l4")
    shutil.copytree(green_dir, missing_l4_dir)
    for drop_name in ("aggregate.json", "L4.json"):
        dp = os.path.join(missing_l4_dir, drop_name)
        if os.path.exists(dp):
            os.remove(dp)
    run_step(
        step="mutation.missing_l4_aggregate",
        argv=["check-ci", "--aggregate-receipts", missing_l4_dir, "--lanes", "docs/delivery/lanes.toml", "--json"],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/missing-l4-aggregate",
        fault={"class": "missing_lane_receipt", "library": fixtures_mf_digest, "trial": 3, "control": "check-ci::aggregate-receipts"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("qualified") is False and p.get("lanes_missing") == ["L4"]
            and p.get("formats_output_digest") is None,
            f"missing L4 not detected: {p}",
        ),
    )

    # 8c. Finding 8.1: NOT-RUN value in checks.kv MUST fail --emit-receipt (never dropped silently).
    not_run_kv = os.path.join(tmpdir, "not_run.kv")
    with open(not_run_kv, "w", encoding="utf-8") as fh:
        fh.write("check-roster=PASS\ncheck-deps=NOT-RUN\n")
    run_step(
        step="mutation.emit_rejects_not_run",
        argv=[
            "check-ci", "--emit-receipt", os.path.join(tmpdir, "bad_not_run.json"),
            "--lane", "L1", "--target", "x86_64-unknown-linux-gnu", "--mode", "debug",
            "--lanes", "docs/delivery/lanes.toml", "--roster", "docs/delivery/roster.toml",
            "--profiles", "registries/build_profiles.toml", "--resolved-profiles", "m0,m0-kill-fsql",
            "--stack-lock", "franken-stack.lock", "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
            "--golden", "data/golden/bd-008", "--candidate-rev", cand_rev,
            "--runner-operator", "owner", "--runner-model-family", "gemini",
            "--declared-covered", "true", "--evidence-class", "local_synthetic",
            "--checks-file", not_run_kv, "--ka-sub-12-digest", KA_SUB_12_OUT_DIGEST,
            "--verdict", "PASS", "--json",
        ],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/finding-8.1-reject-not-run",
        fault={"class": "check_status_not_run", "library": fixtures_mf_digest, "trial": 4, "control": "check-ci::parse_checks_kv"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and any("ci_checks_invalid_value" in d for d in p.get("diagnostics", [])),
            f"NOT-RUN check not rejected: {p}",
        ),
    )

    # 8d. Finding 8.2: missing --plan file and absent --resolved-profiles MUST fail closed.
    run_step(
        step="mutation.emit_rejects_missing_plan",
        argv=[
            "check-ci", "--emit-receipt", os.path.join(tmpdir, "bad_plan.json"),
            "--lane", "L1", "--target", "x86_64-unknown-linux-gnu", "--mode", "debug",
            "--lanes", "docs/delivery/lanes.toml", "--roster", "docs/delivery/roster.toml",
            "--profiles", "registries/build_profiles.toml", "--resolved-profiles", "m0,m0-kill-fsql",
            "--stack-lock", "franken-stack.lock", "--plan", os.path.join(tmpdir, "nonexistent_plan.md"),
            "--golden", "data/golden/bd-008", "--candidate-rev", cand_rev,
            "--runner-operator", "owner", "--runner-model-family", "gemini",
            "--declared-covered", "true", "--evidence-class", "local_synthetic",
            "--checks-file", checks_kv, "--ka-sub-12-digest", KA_SUB_12_OUT_DIGEST,
            "--verdict", "PASS", "--json",
        ],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/finding-8.2-missing-plan",
        fault={"class": "missing_receipt_input", "library": fixtures_mf_digest, "trial": 5, "control": "check-ci::emit-receipt"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and any("ci_plan_read" in d for d in p.get("diagnostics", [])),
            f"missing plan not rejected: {p}",
        ),
    )
    run_step(
        step="mutation.emit_rejects_absent_resolved_profiles",
        argv=[
            "check-ci", "--emit-receipt", os.path.join(tmpdir, "no_resolved.json"),
            "--lane", "L1", "--target", "x86_64-unknown-linux-gnu", "--mode", "debug",
            "--lanes", "docs/delivery/lanes.toml", "--roster", "docs/delivery/roster.toml",
            "--profiles", "registries/build_profiles.toml",
            "--stack-lock", "franken-stack.lock", "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
            "--golden", "data/golden/bd-008", "--candidate-rev", cand_rev,
            "--runner-operator", "owner", "--runner-model-family", "gemini",
            "--declared-covered", "true", "--evidence-class", "local_synthetic",
            "--checks-file", checks_kv, "--ka-sub-12-digest", KA_SUB_12_OUT_DIGEST,
            "--verdict", "PASS", "--json",
        ],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/finding-8.2-absent-resolved-profiles",
        fault={"class": "absent_resolved_profiles", "library": fixtures_mf_digest, "trial": 6, "control": "check-ci::emit-receipt"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and any("resolved_profiles" in d for d in p.get("diagnostics", [])),
            f"absent resolved_profiles not rejected: {p}",
        ),
    )

    # 8e. Finding 8.3: KA-SUB-12 divergence on L3 breaks bitwise_portable_digest in aggregate.
    ka_div_dir = os.path.join(tmpdir, "ka_diverged")
    shutil.copytree(green_dir, ka_div_dir)
    if os.path.exists(os.path.join(ka_div_dir, "aggregate.json")):
        os.remove(os.path.join(ka_div_dir, "aggregate.json"))
    run_step(
        step="mutation.ka_sub_12_divergence_emit",
        argv=[
            "check-ci", "--emit-receipt", os.path.join(ka_div_dir, "L3.json"),
            "--lane", "L3", "--target", "aarch64-apple-darwin", "--mode", "debug",
            "--lanes", "docs/delivery/lanes.toml", "--roster", "docs/delivery/roster.toml",
            "--profiles", "registries/build_profiles.toml", "--resolved-profiles", "m0,m0-kill-fsql",
            "--stack-lock", "franken-stack.lock", "--plan", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md",
            "--golden", "data/golden/bd-008", "--candidate-rev", cand_rev,
            "--runner-operator", "owner", "--runner-model-family", "gemini",
            "--declared-covered", "true", "--evidence-class", "local_synthetic",
            "--checks-file", checks_kv, "--ka-sub-12-digest", "blake3:" + ("f" * 64),
            "--formats-output-digest", FORMATS_OUT_DIGEST,
            "--verdict", "PASS", "--json",
        ],
        inputs=base_inputs,
        expect_rc=0,
        expected_src="BD-008/finding-8.3-ka-divergence-emit",
        fault={"class": "ka_sub_12_cross_lane_divergence", "library": fixtures_mf_digest, "trial": 7, "control": "check-ci::compute_determinism_digests"},
    )
    run_step(
        step="mutation.ka_sub_12_divergence_blocks_aggregate",
        argv=["check-ci", "--aggregate-receipts", ka_div_dir, "--lanes", "docs/delivery/lanes.toml", "--json"],
        inputs=base_inputs,
        expect_rc=1,
        expected_src="BD-008/finding-8.3-ka-divergence-aggregate",
        fault={"class": "ka_sub_12_cross_lane_divergence", "library": fixtures_mf_digest, "trial": 8, "control": "check-ci::aggregate-receipts"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and p.get("qualified") is False
            and any("ci_agg_bitwise_mismatch" in d for d in p.get("diagnostics", [])),
            f"KA-SUB-12 divergence did not block aggregate: {p}",
        ),
    )

    # Mutate only L3's formats digest, remove only that value, or stale only its candidate.
    for trial, (name, field, value, code) in enumerate([
        ("digest_mismatch", "formats_output_digest", tl.blake3_bytes(b"diverged formats"), "ci_agg_formats_mismatch"),
        ("missing_digest", "formats_output_digest", None, "ci_agg_formats_missing"),
        ("stale_candidate", "candidate_rev", "0" * 40 if cand_rev != "0" * 40 else "1" * 40, "ci_agg_stale_lane"),
    ], start=40):
        case_dir = os.path.join(tmpdir, code)
        os.makedirs(case_dir)
        for lid, parsed in lane_receipts.items():
            row = {**parsed, field: value} if lid == "L3" else parsed
            with open(os.path.join(case_dir, f"{lid}.json"), "w", encoding="utf-8") as fh:
                fh.write(tl.canonical_json(row) + "\n")
        run_step(
            step=f"mutation.formats_{name}",
            argv=["check-ci", "--aggregate-receipts", case_dir, "--lanes", "docs/delivery/lanes.toml", "--json"],
            inputs=base_inputs,
            expect_rc=1,
            expected_src="BD-013/paired-formats-receipts",
            fault={"class": code, "library": fixtures_mf_digest, "trial": trial, "control": "check-ci::aggregate-receipts"},
            extra_check=lambda _o, _e, p, diagnostic=code: (
                isinstance(p, dict) and p.get("verdict") == "FAIL" and p.get("qualified") is False
                and p.get("formats_output_digest") is None
                and any(diagnostic in d and "L3" in d for d in p.get("diagnostics", [])),
                f"expected {diagnostic} for L3: {p}",
            ),
        )

    # 8f. Findings 8.4 & 8.5: cargo metadata derives covered scope on [dependencies.x] fsqlite-core
    # inside xtask member and blocks unlisted runner WITHOUT --require-listed.
    cov_ws = os.path.join(tmpdir, "cov_ws")
    os.makedirs(os.path.join(cov_ws, "vendor_fsqlite", "src"), exist_ok=True)
    os.makedirs(os.path.join(cov_ws, "xtask", "src"), exist_ok=True)
    with open(os.path.join(cov_ws, "Cargo.toml"), "w", encoding="utf-8") as fh:
        fh.write('[workspace]\nmembers = ["xtask", "vendor_fsqlite"]\nresolver = "2"\n')
    with open(os.path.join(cov_ws, "vendor_fsqlite", "Cargo.toml"), "w", encoding="utf-8") as fh:
        fh.write('[package]\nname = "fsqlite-core"\nversion = "0.1.0"\nedition = "2021"\n')
    with open(os.path.join(cov_ws, "vendor_fsqlite", "src", "lib.rs"), "w", encoding="utf-8") as fh:
        fh.write("")
    with open(os.path.join(cov_ws, "xtask", "Cargo.toml"), "w", encoding="utf-8") as fh:
        fh.write('[package]\nname = "xtask"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies.x]\npackage = "fsqlite-core"\npath = "../vendor_fsqlite"\n')
    with open(os.path.join(cov_ws, "xtask", "src", "lib.rs"), "w", encoding="utf-8") as fh:
        fh.write("")
    run_step(
        step="mutation.derived_covered_fsqlite_core_blocks_unlisted",
        argv=[
            "check-ci", "--check-runner", "--roster", "docs/delivery/roster.toml",
            "--workspace", cov_ws,
            "--runner-operator", "unlisted-party", "--runner-model-family", "unknown-model",
            "--json",
        ],
        inputs={"bin:xtask": bin_digest, "roster": roster_digest},
        expect_rc=1,
        expected_src="BD-008/finding-8.4-8.5-derived-covered-table-dep",
        fault={"class": "unadmitted_ci_runner_covered_metadata", "library": fixtures_mf_digest, "trial": 9, "control": "check-ci::detect_covered_packages"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict)
            and p.get("admitted") is False
            and p.get("derived_covered") is True
            and "fsqlite-core" in (p.get("covered_crates") or [])
            and "ci_runner_absent_from_roster" in (p.get("diagnostic") or ""),
            f"derived covered fsqlite-core did not block unlisted runner: {p}",
        ),
    )

    # 8g. Finding 8.8: --check-matrix MUST fail closed on missing --workflow file.
    run_step(
        step="mutation.check_matrix_missing_workflow",
        argv=[
            "check-ci", "--check-matrix", "docs/delivery/lanes.toml",
            "--workflow", os.path.join(tmpdir, "nonexistent_ci.yml"), "--json",
        ],
        inputs={"bin:xtask": bin_digest, "lanes": lanes_digest},
        expect_rc=1,
        expected_src="BD-008/finding-8.8-missing-workflow",
        fault={"class": "missing_workflow_file", "library": fixtures_mf_digest, "trial": 10, "control": "check-ci::check-matrix"},
        extra_check=lambda _o, _e, p: (
            isinstance(p, dict) and any("ci_wf_read" in d for d in p.get("diagnostics", [])),
            f"missing workflow silently passed: {p}",
        ),
    )

    # A preserved step name must not hide a no-op replacement on the native path.
    no_op_driver = os.path.join(tmpdir, "noop-dsr-lane.sh")
    with open(driver_path, encoding="utf-8") as fh:
        source = fh.read()
    test_command = 'cargo test "${cargo_flags[@]}" --no-fail-fast'
    if test_command not in source:
        raise ValueError("native driver mutation no longer selects the foundation gate")
    with open(no_op_driver, "w", encoding="utf-8") as fh:
        fh.write(source.replace(test_command, ": ", 1))
    for step, driver, diagnostic, trial in [
        ("noop_dsr_driver", no_op_driver, "ci_dsr_input_drift", 17),
        ("missing_dsr_driver", os.path.join(tmpdir, "absent-dsr-lane.sh"), "ci_dsr_input_read", 18),
    ]:
        run_step(
            step=f"mutation.{step}",
            argv=["check-ci", "--check-matrix", "docs/delivery/lanes.toml", "--lane-driver", driver, "--json"],
            inputs=base_inputs,
            expect_rc=1,
            expected_src="BD-008/native-lane-driver",
            fault={"class": step, "library": fixtures_mf_digest, "trial": trial, "control": "check-ci::check-matrix"},
            extra_check=lambda _o, _e, payload, expected=diagnostic: (
                isinstance(payload, dict) and any(expected in line for line in payload.get("diagnostics", [])),
                f"expected {expected}: {payload}",
            ),
        )

    # 8h. Individual negative ADR, matrix, workflow, and receipt fixtures.
    neg_cases = [
        ("mutation.lanes_missing_l4", ["check-ci", "--check-matrix", "data/fixtures/bd-008/lanes_missing_l4.toml", "--json"], "data/fixtures/bd-008/lanes_missing_l4.toml", "missing_release_lane", 11),
        ("mutation.wf_no_cargo_deny_guard", ["check-ci", "--check-matrix", "docs/delivery/lanes.toml", "--workflow", "data/fixtures/bd-008/ci_missing_cargo_deny_guard.yml", "--json"], "data/fixtures/bd-008/ci_missing_cargo_deny_guard.yml", "missing_cargo_deny_guard", 12),
        ("mutation.wf_cargo_deny_env_only", ["check-ci", "--check-matrix", "docs/delivery/lanes.toml", "--workflow", "data/fixtures/bd-008/ci_cargo_deny_env_only.yml", "--json"], "data/fixtures/bd-008/ci_cargo_deny_env_only.yml", "cargo_deny_env_only", 13),
        ("mutation.wf_roster_after_test", ["check-ci", "--check-matrix", "docs/delivery/lanes.toml", "--workflow", "data/fixtures/bd-008/ci_roster_after_test.yml", "--json"], "data/fixtures/bd-008/ci_roster_after_test.yml", "late_roster_gate", 14),
        ("mutation.wf_missing_needs_result", ["check-ci", "--check-matrix", "docs/delivery/lanes.toml", "--workflow", "data/fixtures/bd-008/ci_missing_needs_lane_result.yml", "--json"], "data/fixtures/bd-008/ci_missing_needs_lane_result.yml", "missing_needs_lane_result", 15),
        ("mutation.wf_fixture_in_live_ci", ["check-ci", "--check-matrix", "docs/delivery/lanes.toml", "--workflow", "data/fixtures/bd-008/ci_fixture_in_live_ci.yml", "--json"], "data/fixtures/bd-008/ci_fixture_in_live_ci.yml", "fixture_in_live_ci", 16),
        ("mutation.adr_lead_01_bad_rts", ["check-ci", "--check-adr-file", "ADR-LEAD-01", "data/fixtures/bd-008/adr_lead_01_bad_rts.md", "--json"], "data/fixtures/bd-008/adr_lead_01_bad_rts.md", "adr_contradicts_ruling", 17),
        ("mutation.adr_lead_04_bad_exit3", ["check-ci", "--check-adr-file", "ADR-LEAD-04", "data/fixtures/bd-008/adr_lead_04_bad_exit3.md", "--json"], "data/fixtures/bd-008/adr_lead_04_bad_exit3.md", "adr_contradicts_ruling", 18),
        ("mutation.adr_lead_05_non_305", ["check-ci", "--check-adr-file", "ADR-LEAD-05", "data/fixtures/bd-008/adr_lead_05_bad_dedicated_code.md", "--json"], "data/fixtures/bd-008/adr_lead_05_bad_dedicated_code.md", "adr_contradicts_ruling", 19),
        ("mutation.adr_lead_05_no_ded_clause", ["check-ci", "--check-adr-file", "ADR-LEAD-05", "data/fixtures/bd-008/adr_lead_05_missing_no_dedicated.md", "--json"], "data/fixtures/bd-008/adr_lead_05_missing_no_dedicated.md", "adr_contradicts_ruling", 20),
        ("mutation.adr_lead_03_no_prov", ["check-ci", "--check-adr-file", "ADR-LEAD-03", "data/fixtures/bd-008/adr_lead_03_missing_provenance.md", "--json"], "data/fixtures/bd-008/adr_lead_03_missing_provenance.md", "adr_missing_provenance", 21),
        ("mutation.adr_lead_08_no_l9_03", ["check-ci", "--check-adr-file", "ADR-LEAD-08", "data/fixtures/bd-008/adr_lead_08_missing_l9_03.md", "--json"], "data/fixtures/bd-008/adr_lead_08_missing_l9_03.md", "adr_missing_provenance", 22),
        ("mutation.adr_rng_01_no_trunc", ["check-ci", "--check-adr-file", "ADR-RNG-01", "data/fixtures/bd-008/adr_rng_01_missing_truncation.md", "--json"], "data/fixtures/bd-008/adr_rng_01_missing_truncation.md", "adr_missing_truncation", 23),
        ("mutation.adr_rng_01_shared_key", ["check-ci", "--check-adr-file", "ADR-RNG-01", "data/fixtures/bd-008/adr_rng_01_shared_key_truncation.md", "--json"], "data/fixtures/bd-008/adr_rng_01_shared_key_truncation.md", "adr_weak_truncation", 24),
        ("mutation.receipt_no_toolchain", ["check-ci", "--validate-receipt", "data/fixtures/bd-008/receipt_missing_toolchain.json", "--json"], "data/fixtures/bd-008/receipt_missing_toolchain.json", "receipt_missing_toolchain", 25),
    ]
    for step_name, argv, fix_rel, fclass, trial in neg_cases:
        fix_dig = tl.blake3_file(fpath(fix_rel))
        run_step(
            step=step_name,
            argv=argv,
            inputs={"bin:xtask": bin_digest, "fixture": fix_dig, "fixtures_manifest": fixtures_mf_digest},
            expect_rc=1,
            expected_src=f"BD-008/{step_name}",
            fault={"class": fclass, "library": fixtures_mf_digest, "trial": trial, "control": "check-ci"},
            extra_check=lambda _o, _e, p: (isinstance(p, dict) and p.get("verdict") == "FAIL", "expected FAIL verdict"),
        )
finally:
    shutil.rmtree(tmpdir, ignore_errors=True)

summary = writer.finish_and_write(LOG_PATH)
print(json.dumps(summary, sort_keys=True, separators=(",", ":")))
sys.exit(0 if summary["verdict"] == "PASS" else 1)
