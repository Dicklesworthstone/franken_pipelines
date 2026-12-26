"""BD-238 (INT-AS-001) isolated BuildProfile matrix & seeded fault verification driver."""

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

FD_FSQL_00_REV = "2fd94f0f7a7525f4676f46830df2226406b5f74c"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


def fpath(rel: str) -> str:
    return os.path.join(REPO_ROOT, rel)


def fd_as_00_identity():
    """asupersync's package id, metadata source and Cargo.lock entry, as franken-stack.lock's FD-AS-00 row pins them.

    BD-950 (docs/delivery/decisions/odr_bd950_asupersync_git_pin_20261225_01.md) moved the row from crates.io
    `=0.7.0` to a git revision, which Cargo.lock records with no checksum.
    """
    with open(fpath("franken-stack.lock"), "rb") as fh:
        rows = tomllib.load(fh).get("foundation") or []
    row = next(r for r in rows if r.get("id") == "FD-AS-00")
    version = row["pin"].lstrip("=")
    if row["posture"] == "consume-git":
        repo = row["source"].removeprefix("git+").split("?")[0].split("#")[0]
        rev = row["git_rev"]
        source = f"git+{repo}?rev={rev}#{rev}"
        return f"git+{repo}?rev={rev}#{version}", source, version, None
    if row["posture"] == "consume-registry":
        return f"{CRATES_IO}#asupersync@{version}", CRATES_IO, version, row["checksum"]
    raise SystemExit(f"FD-AS-00 posture {row['posture']!r} is neither consume-git nor consume-registry")


AS_ID, AS_SOURCE, AS_VERSION, AS_CHECKSUM = fd_as_00_identity()


def asupersync_lock(checksum):
    """A one-package Cargo.lock for asupersync at the pinned source, with `checksum` or none."""
    text = f'version = 4\n[[package]]\nname = "asupersync"\nversion = "{AS_VERSION}"\nsource = "{AS_SOURCE}"\n'
    return text + (f'checksum = "{checksum}"\n' if checksum else "")


def parse_json(raw: str) -> dict:
    try:
        obj = json.loads(raw)
        return obj if isinstance(obj, dict) else {}
    except Exception:
        return {}


def clip(text: str) -> str:
    """A failure reason within the log's 512-byte limit."""
    return text.encode("utf-8")[:512].decode("utf-8", "ignore")


# Every planted fault, in trial order. The run registers this list before the first trial.
FAULTS = [
    "duplicate_asupersync_id",
    "asupersync_checksum_mismatch",
    "forbidden_smol_build_dep",
    "accidental_asupersync_executor",
    "fsqlite_on_kill_fsql",
    "fnx_before_m3_admission",
    "workspace_union_evidence",
    "swapped_profile_row_digest",
    "cx_outside_confined_crate",
]
MUTATION_LIBRARY = tl.blake3_bytes(tl.canonical_json(FAULTS).encode("utf-8"))


def make_fixture_meta(extra_pkgs=None, extra_svc_deps=None, extra_nodes=None):
    pkgs = [
        {
            "id": "ws#fpline-service@0.0.1",
            "name": "fpline-service",
            "version": "0.0.1",
            "source": None,
            "manifest_path": "/tmp/ws/svc/Cargo.toml",
            "targets": [{"kind": ["bin"], "name": "fplined"}],
            "dependencies": [],
            "features": {"m0": [], "projection-fsqlite": [], "projection-segments": []},
        },
        {
            "id": "ws#fpline-cli@0.0.1",
            "name": "fpline-cli",
            "version": "0.0.1",
            "source": None,
            "manifest_path": "/tmp/ws/cli/Cargo.toml",
            "targets": [{"kind": ["bin"], "name": "fpline"}],
            "dependencies": [],
            "features": {"m0": []},
        },
        {
            "id": AS_ID,
            "name": "asupersync",
            "version": AS_VERSION,
            "source": AS_SOURCE,
            "manifest_path": "/tmp/c/as/Cargo.toml",
            "targets": [],
            "dependencies": [],
            "features": {},
        },
    ]
    if extra_pkgs:
        pkgs.extend(extra_pkgs)
    svc_deps = [
        {
            "pkg": AS_ID,
            "name": "asupersync",
            "dep_kinds": [{"kind": None}],
        }
    ]
    if extra_svc_deps:
        svc_deps.extend(extra_svc_deps)
    nodes = [
        {"id": "ws#fpline-service@0.0.1", "features": ["m0"], "deps": svc_deps},
        {
            "id": "ws#fpline-cli@0.0.1",
            "features": ["m0"],
            "deps": [
                {
                    "pkg": AS_ID,
                    "name": "asupersync",
                    "dep_kinds": [{"kind": None}],
                }
            ],
        },
        {
            "id": AS_ID,
            "features": [],
            "deps": [],
        },
    ]
    if extra_nodes:
        nodes.extend(extra_nodes)
    return {
        "workspace_root": "/tmp/ws",
        "workspace_members": ["ws#fpline-service@0.0.1", "ws#fpline-cli@0.0.1"],
        "packages": pkgs,
        "resolve": {"root": None, "nodes": nodes},
    }


bin_digest = tl.blake3_file(XTASK_BIN)
stack_lock_digest = tl.blake3_file(fpath("franken-stack.lock"))
profiles_digest = tl.blake3_file(fpath("registries/build_profiles.toml"))
cargo_lock_digest = tl.blake3_file(fpath("Cargo.lock"))
fuzz_digest = tl.blake3_file(fpath("registries/fuzz_targets.toml"))
git_label, commit_dig = tl.commit_digest(REPO_ROOT, [stack_lock_digest, profiles_digest, cargo_lock_digest])

writer = tl.TestlogWriter(
    bead="BD-238",
    repo_root=REPO_ROOT,
    script_path=SCRIPT_PATH,
    build_profile="m0",
    start_inputs={
        "bin:xtask": bin_digest,
        "build_profiles": profiles_digest,
        "cargo_lock": cargo_lock_digest,
        "commit": commit_dig,
        "fixtures": fuzz_digest,
        "mutation_library": MUTATION_LIBRARY,
        "registry": profiles_digest,
        "stack_lock": stack_lock_digest,
    },
    git_label=git_label,
)

with tempfile.TemporaryDirectory(prefix="fpline-bd238-int-as-") as tmpdir:
    out_m0 = os.path.join(tmpdir, "out_m0")
    out_fb = os.path.join(tmpdir, "out_fb")

    # 1. Live isolated profile: m0 (Checks (a), (b), (c), (d)). FD-AS-00 brings rand through nkeys and FD-FSQL-00
    # through fsqlite-func, -pager and -wal. BD-950's owner decision admits rand only there (L4_FOUNDATION_WRAPPERS),
    # so the live graph must PASS outright; rand reached any other way is a failure.
    p_m0, e_m0, dt_m0 = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["int-as", "--root", REPO_ROOT, "--profile", "m0", "--out-dir", out_m0, "--json"],
        REPO_ROOT,
    )
    j_m0 = parse_json(p_m0.stdout)
    w_m0 = (j_m0.get("witnesses") or [{}])[0]
    m0_procs = w_m0.get("processes") or []
    m0_has_fsql = any(bool(pr.get("fsqlite_ids")) for pr in m0_procs)
    m0_runtime_hits = [h for pr in m0_procs for h in (pr.get("forbidden_runtime_hits") or [])]
    m0_failures = w_m0.get("failures") or []
    m0_row_dig = w_m0.get("build_profiles_row_digest") or ""
    m0_ok = (
        p_m0.returncode == 0
        and w_m0.get("stage") == "M0/profile:m0"
        and m0_has_fsql
        and not m0_runtime_hits
        and not (w_m0.get("refusal_codes") or [])
        and w_m0.get("verdict") == "PASS"
        and not m0_failures
        and os.path.isfile(os.path.join(out_m0, "witness_m0.json"))
        and os.path.isfile(os.path.join(out_m0, "native_inventory_m0.json"))
    )
    m0_obs_state = "PASS" if w_m0.get("verdict") == "PASS" else f"FAIL:{m0_failures}"
    writer.emit(
        step="profile.m0.resolve",
        gate=None,
        stage=None,
        inputs={
            "bin:xtask": bin_digest,
            "build_profiles": profiles_digest,
            "cargo_lock": cargo_lock_digest,
            "stack_lock": stack_lock_digest,
        },
        expected={"t": "str", "v": "M0/profile:m0:fsqlite=True:rt_hits=0", "src": "spec:BD-238"},
        observed={"t": "str", "v": f"{w_m0.get('stage')}:fsqlite={m0_has_fsql}:rt_hits={len(m0_runtime_hits)}"},
        cmp_op="eq",
        verdict="PASS" if m0_ok else "FAIL",
        decision="accepted" if w_m0.get("verdict") == "PASS" else "refused",
        reason=None if m0_ok else clip(f"rc={p_m0.returncode} state={m0_obs_state} err={j_m0.get('error') or m0_failures}"),
        refusal=None,
        fault=None,
        exec_rec=e_m0,
        elapsed_ms=dt_m0,
    )

    # 2. Live isolated profile: m0-kill-fsql (fsqlite ABSENT, single asupersync, no fnx, distinct row digest)
    p_fb, e_fb, dt_fb = tl.run_binary(
        "xtask",
        XTASK_BIN,
        bin_digest,
        ["int-as", "--root", REPO_ROOT, "--profile", "m0-kill-fsql", "--out-dir", out_fb, "--json"],
        REPO_ROOT,
    )
    j_fb = parse_json(p_fb.stdout)
    w_fb = (j_fb.get("witnesses") or [{}])[0]
    fb_procs = w_fb.get("processes") or []
    fb_has_fsql = any(bool(pr.get("fsqlite_ids")) for pr in fb_procs)
    fb_runtime_hits = [h for pr in fb_procs for h in (pr.get("forbidden_runtime_hits") or [])]
    fb_failures = w_fb.get("failures") or []
    fb_row_dig = w_fb.get("build_profiles_row_digest") or ""
    fb_ok = (
        p_fb.returncode == 0
        and w_fb.get("stage") == "M0/profile:m0-kill-fsql"
        and not fb_has_fsql
        and not fb_runtime_hits
        and not (w_fb.get("refusal_codes") or [])
        and w_fb.get("verdict") == "PASS"
        and not fb_failures
        and bool(fb_row_dig)
        and fb_row_dig != m0_row_dig
        and os.path.isfile(os.path.join(out_fb, "witness_m0-kill-fsql.json"))
        and os.path.isfile(os.path.join(out_fb, "native_inventory_m0-kill-fsql.json"))
    )
    writer.emit(
        step="profile.m0_kill_fsql.resolve",
        gate=None,
        stage=None,
        inputs={
            "bin:xtask": bin_digest,
            "build_profiles": profiles_digest,
            "cargo_lock": cargo_lock_digest,
            "stack_lock": stack_lock_digest,
        },
        expected={"t": "str", "v": "M0/profile:m0-kill-fsql:fsqlite=False:rt_hits=0", "src": "spec:BD-238"},
        observed={"t": "str", "v": f"{w_fb.get('stage')}:fsqlite={fb_has_fsql}:rt_hits={len(fb_runtime_hits)}"},
        cmp_op="eq",
        verdict="PASS" if fb_ok else "FAIL",
        decision="accepted" if w_fb.get("verdict") == "PASS" else "refused",
        reason=None if fb_ok else clip(f"rc={p_fb.returncode} err={j_fb.get('error') or fb_failures}"),
        refusal=None,
        fault=None,
        exec_rec=e_fb,
        elapsed_ms=dt_fb,
    )

    # 3. Clean fixture pair proving exit 0 PASS on both m0 (with pinned fsqlite) and m0-kill-fsql (without fsqlite)
    clean_lock_path = os.path.join(tmpdir, "clean_cargo.lock")
    with open(clean_lock_path, "w", encoding="utf-8") as fh:
        fh.write(asupersync_lock(AS_CHECKSUM))
    for step_id, prof_name, with_fsql in [
        ("fixture.m0.clean_pass", "m0", True),
        ("fixture.m0_kill_fsql.clean_pass", "m0-kill-fsql", False),
    ]:
        meta_obj = (
            make_fixture_meta(
                extra_pkgs=[{
                    "id": f"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_REV}#fsqlite@0.5.1",
                    "name": "fsqlite",
                    "version": "0.5.1",
                    "source": f"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_REV}",
                    "manifest_path": "/tmp/fsql/Cargo.toml",
                    "targets": [],
                    "dependencies": [],
                    "features": {},
                }],
                extra_svc_deps=[{
                    "pkg": f"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_REV}#fsqlite@0.5.1",
                    "name": "fsqlite",
                    "dep_kinds": [{"kind": None}],
                }],
                extra_nodes=[{
                    "id": f"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_REV}#fsqlite@0.5.1",
                    "features": [],
                    "deps": [],
                }],
            )
            if with_fsql
            else make_fixture_meta()
        )
        cfile = os.path.join(tmpdir, f"{step_id}.json")
        with open(cfile, "w", encoding="utf-8") as fh:
            json.dump(meta_obj, fh)
        cdig = tl.blake3_file(cfile)
        cp, cex, cdt = tl.run_binary(
            "xtask",
            XTASK_BIN,
            bin_digest,
            [
                "int-as",
                "--root",
                REPO_ROOT,
                "--fixture",
                cfile,
                "--profile",
                prof_name,
                "--cargo-lock",
                clean_lock_path,
                "--json",
            ],
            REPO_ROOT,
        )
        cj = parse_json(cp.stdout)
        cw = (cj.get("witnesses") or [{}])[0]
        cok = cp.returncode == 0 and cj.get("passed") is True and cw.get("verdict") == "PASS"
        writer.emit(
            step=step_id,
            gate=None,
            stage=None,
            seed={"kind": "fixture", "value": step_id},
            inputs={"bin:xtask": bin_digest, "fixture": cdig, "stack_lock": stack_lock_digest},
            expected={"t": "str", "v": f"M0/profile:{prof_name}:PASS", "src": f"fixture:{cdig}"},
            observed={"t": "str", "v": f"{cw.get('stage')}:{cw.get('verdict')}"},
            cmp_op="eq",
            verdict="PASS" if cok else "FAIL",
            decision="accepted" if cok else "refused",
            reason=None if cok else clip(f"rc={cp.returncode} failures={cw.get('failures')}"),
            refusal=None,
            fault=None,
            exec_rec=cex,
            elapsed_ms=cdt,
        )

    # 4. Seeded planted faults through real compiled `xtask int-as --fixture ...`
    bad_lock_path = os.path.join(tmpdir, "bad_cargo.lock")
    # The pinned source with a checksum the row does not have: a wrong one for a crates.io row, any one for a git row.
    with open(bad_lock_path, "w", encoding="utf-8") as fh:
        fh.write(asupersync_lock("0" * 64))
    bad_cx_dir = os.path.join(tmpdir, "bad_cx")
    os.makedirs(os.path.join(bad_cx_dir, "fpline-units", "src"), exist_ok=True)
    with open(os.path.join(bad_cx_dir, "fpline-units", "src", "lib.rs"), "w", encoding="utf-8") as fh:
        fh.write("use asupersync::Cx;\npub fn leaked(_cx: &Cx) {}\n")

    def run_fault(step_name, trial, fault_class, meta_obj, profile_arg, extra_args, expect_refusal=None, lock_file=clean_lock_path):
        if FAULTS[trial - 1] != fault_class:
            raise AssertionError(f"{step_name}: trial {trial} is not registered as {fault_class}")
        fix_file = os.path.join(tmpdir, f"{step_name}.json")
        with open(fix_file, "w", encoding="utf-8") as fh:
            json.dump(meta_obj, fh)
        fix_dig = tl.blake3_file(fix_file)
        argv = [
            "int-as",
            "--root",
            REPO_ROOT,
            "--fixture",
            fix_file,
            "--profile",
            profile_arg,
            "--cargo-lock",
            lock_file,
            "--json",
        ] + extra_args
        proc, ex, dt = tl.run_binary("xtask", XTASK_BIN, bin_digest, argv, REPO_ROOT)
        js = parse_json(proc.stdout)
        w = (js.get("witnesses") or [{}])[0]
        ref_codes = w.get("refusal_codes") or []
        caught = proc.returncode != 0 and js.get("passed") is False
        if expect_refusal is not None:
            caught = caught and expect_refusal in ref_codes
        ref_obj = None
        if expect_refusal is not None and expect_refusal in ref_codes:
            titles = {
                "FPLINE-REF-500": "StackLockMismatch",
                "FPLINE-REF-501": "SecondAsupersyncId",
                "FPLINE-REF-502": "CxOutsideConfined",
            }
            ref_obj = {"code": expect_refusal, "title": titles[expect_refusal]}
        writer.emit(
            step=step_name,
            gate=None,
            stage=None,
            seed={"kind": "fixture", "value": f"{step_name}:{trial}"},
            inputs={"bin:xtask": bin_digest, "fixture": fix_dig, "stack_lock": stack_lock_digest},
            expected={
                "t": "str",
                "v": expect_refusal or "FAIL",
                "src": f"fixture:{fix_dig}",
            },
            observed={
                "t": "str",
                "v": expect_refusal if (expect_refusal and expect_refusal in ref_codes) else ("FAIL" if caught else "PASS"),
            },
            cmp_op="eq",
            verdict="PASS" if caught else "FAIL",
            decision="refused" if caught else "missed",
            reason=None if caught else clip(f"rc={proc.returncode} ref_codes={ref_codes}"),
            refusal=ref_obj,
            fault={
                "class": fault_class,
                "library": MUTATION_LIBRARY,
                "trial": trial,
                "control": f"INT-AS-001:{fault_class}" if caught else "missed",
            },
            exec_rec=ex,
            elapsed_ms=dt,
        )

    # Fault 1: Duplicate asupersync identity -> FPLINE-REF-501
    run_fault(
        "seeded.duplicate_identity",
        1,
        "duplicate_asupersync_id",
        make_fixture_meta(
            extra_pkgs=[{
                "id": "git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0",
                "name": "asupersync",
                "version": "0.7.0",
                "source": "git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef",
                "manifest_path": "/tmp/as2/Cargo.toml",
                "targets": [],
                "dependencies": [],
                "features": {},
            }],
            extra_svc_deps=[{
                "pkg": "git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0",
                "name": "asupersync",
                "dep_kinds": [{"kind": None}],
            }],
            extra_nodes=[{
                "id": "git+https://github.com/Dicklesworthstone/asupersync?rev=deadbeef#asupersync@0.7.0",
                "features": [],
                "deps": [],
            }],
        ),
        "m0-kill-fsql",
        [],
        expect_refusal="FPLINE-REF-501",
    )

    # Fault 2: Right source and version label with a checksum the pin does not have -> FPLINE-REF-500
    run_fault(
        "seeded.checksum_mismatch",
        2,
        "asupersync_checksum_mismatch",
        make_fixture_meta(),
        "m0-kill-fsql",
        [],
        expect_refusal="FPLINE-REF-500",
        lock_file=bad_lock_path,
    )

    # Fault 3: Forbidden `smol` in build dependency closure
    run_fault(
        "seeded.smol_build_closure",
        3,
        "forbidden_smol_build_dep",
        make_fixture_meta(
            extra_pkgs=[{
                "id": "registry+https://github.com/rust-lang/crates.io-index#smol@2.0.0",
                "name": "smol",
                "version": "2.0.0",
                "source": "registry+https://github.com/rust-lang/crates.io-index",
                "manifest_path": "/tmp/smol/Cargo.toml",
                "targets": [],
                "dependencies": [],
                "features": {},
            }],
            extra_svc_deps=[{
                "pkg": "registry+https://github.com/rust-lang/crates.io-index#smol@2.0.0",
                "name": "smol",
                "dep_kinds": [{"kind": "build"}],
            }],
            extra_nodes=[{
                "id": "registry+https://github.com/rust-lang/crates.io-index#smol@2.0.0",
                "features": [],
                "deps": [],
            }],
        ),
        "m0-kill-fsql",
        [],
    )

    # Fault 4: Accidental ftui `asupersync-executor` feature activation
    run_fault(
        "seeded.executor_activation",
        4,
        "accidental_asupersync_executor",
        make_fixture_meta(
            extra_pkgs=[{
                "id": "registry+https://github.com/rust-lang/crates.io-index#ftui-runtime@0.11.1",
                "name": "ftui-runtime",
                "version": "0.11.1",
                "source": "registry+https://github.com/rust-lang/crates.io-index",
                "manifest_path": "/tmp/ftui/Cargo.toml",
                "targets": [],
                "dependencies": [],
                "features": {},
            }],
            extra_svc_deps=[{
                "pkg": "registry+https://github.com/rust-lang/crates.io-index#ftui-runtime@0.11.1",
                "name": "ftui-runtime",
                "dep_kinds": [{"kind": None}],
            }],
            extra_nodes=[{
                "id": "registry+https://github.com/rust-lang/crates.io-index#ftui-runtime@0.11.1",
                "features": ["asupersync-executor"],
                "deps": [],
            }],
        ),
        "m0-kill-fsql",
        [],
    )

    # Fault 5: fsqlite present on m0-kill-fsql fallback
    run_fault(
        "seeded.fallback_with_fsqlite",
        5,
        "fsqlite_on_kill_fsql",
        make_fixture_meta(
            extra_pkgs=[{
                "id": f"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_REV}#fsqlite@0.5.1",
                "name": "fsqlite",
                "version": "0.5.1",
                "source": f"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_REV}",
                "manifest_path": "/tmp/fsql/Cargo.toml",
                "targets": [],
                "dependencies": [],
                "features": {},
            }],
            extra_svc_deps=[{
                "pkg": f"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_REV}#fsqlite@0.5.1",
                "name": "fsqlite",
                "dep_kinds": [{"kind": None}],
            }],
            extra_nodes=[{
                "id": f"git+https://github.com/Dicklesworthstone/frankensqlite?rev={FD_FSQL_00_REV}#fsqlite@0.5.1",
                "features": [],
                "deps": [],
            }],
        ),
        "m0-kill-fsql",
        [],
    )

    # Fault 6: Pre-admission fnx on M0
    run_fault(
        "seeded.fnx_pre_admission",
        6,
        "fnx_before_m3_admission",
        make_fixture_meta(
            extra_pkgs=[{
                "id": "registry+https://github.com/rust-lang/crates.io-index#fnx-runtime@0.4.1",
                "name": "fnx-runtime",
                "version": "0.4.1",
                "source": "registry+https://github.com/rust-lang/crates.io-index",
                "manifest_path": "/tmp/fnx/Cargo.toml",
                "targets": [],
                "dependencies": [],
                "features": {},
            }],
            extra_svc_deps=[{
                "pkg": "registry+https://github.com/rust-lang/crates.io-index#fnx-runtime@0.4.1",
                "name": "fnx-runtime",
                "dep_kinds": [{"kind": None}],
            }],
            extra_nodes=[{
                "id": "registry+https://github.com/rust-lang/crates.io-index#fnx-runtime@0.4.1",
                "features": [],
                "deps": [],
            }],
        ),
        "m0-kill-fsql",
        [],
    )

    # Fault 7: Workspace-unified invocation offered as profile evidence (rejected)
    run_fault(
        "seeded.workspace_union",
        7,
        "workspace_union_evidence",
        make_fixture_meta(),
        "m0-kill-fsql",
        ["--invocation-mode", "workspace-union"],
    )

    # Fault 8: Swapped normal/fallback declared BuildProfile row digest -> FPLINE-REF-500
    swapped_digest = m0_row_dig if m0_row_dig else ("blake3:" + "0" * 64)
    run_fault(
        "seeded.swapped_row_digest",
        8,
        "swapped_profile_row_digest",
        make_fixture_meta(),
        "m0-kill-fsql",
        ["--expected-row-digest", swapped_digest],
        expect_refusal="FPLINE-REF-500",
    )

    # Fault 9: check-cx failure on otherwise clean graph -> FPLINE-REF-502
    run_fault(
        "seeded.cx_in_kernel",
        9,
        "cx_outside_confined_crate",
        make_fixture_meta(),
        "m0-kill-fsql",
        ["--check-cx-root", bad_cx_dir],
        expect_refusal="FPLINE-REF-502",
    )

receipt = writer.finish_and_write(LOG_PATH)
print(tl.canonical_json(receipt))
if receipt["verdict"] != "PASS":
    sys.exit(1)
