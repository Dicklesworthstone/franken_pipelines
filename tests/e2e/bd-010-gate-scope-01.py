#!/usr/bin/env python3
"""Replay BD-010's isolated fixture pairs and stage observed GATE-SCOPE-01 evidence."""

import argparse
import copy
import json
import os
import re
import shutil
import subprocess
import tempfile
import time
import tomllib
import unicodedata
from hmac import compare_digest
from pathlib import Path

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "data/fixtures/bd-010"
MATRIX = FIXTURES / "matrix.json"
PINS = FIXTURES / "pins.json"
PROFILES = ROOT / "registries/build_profiles.toml"
PLAN_LINT = ROOT / "planning/tools/plan_lint.py"
GATE = "GATE-SCOPE-01"
STAGE = GATE + "/M0/profiles"
REFUSAL_TITLES = {
    "FPLINE-REF-500": "StackLockMismatch",
    "FPLINE-REF-501": "SecondAsupersyncId",
    "FPLINE-REF-502": "CxOutsideConfined",
    "FPLINE-REF-509": "ToolchainMismatch",
}
OPERATION_PATHS = {
    "feature_edge": "graph.json",
    "cycle_edge": "graph.json",
    "second_registry_identity": "graph.json",
    "retired_crate_name": "workspace/crates/fpline-survey-calib/Cargo.toml",
    "lift_commit": "workspace/crates/fpline-synth-demo/src/math.rs",
    "filing_claim": "workspace/crates/fpline-stamp/src/lib.rs",
    "retired_alias": "workspace/crates/fpline-integrity/src/lib.rs",
    "lint_token": "doc.md",
    "roster_decision": "roster.toml",
    "floating_branch": "Cargo.toml",
    "contract_heading": "CONTRACT.md",
    "budget_digest": "digests.blake3",
    "wrong_lane_target": "lanes.toml",
    "remove_rss": "fuzz.toml",
}
LIVE = {
    "check-scaffold": ["--allow-populated-lock", "--json"],
    "check-roster": ["docs/delivery/roster.toml", "--json"],
    "check-contract": ["--json"],
    "check-budgets": ["--json"],
    "check-layers": ["--live", "--profile", "{profile}", "--json"],
    "check-scope": ["--live", "--profile", "{profile}", "--json"],
    "check-deps": ["--live-profiles", "--require-m0-pair", "--profile", "{profile}", "--json"],
    "check-stack-lock": ["--live", "--profile", "{profile}", "--json"],
    "check-cx": ["--json"],
    "check-names": ["--json"],
    "check-lifts": ["--json"],
    "check-flags": ["--live", "--json"],
    "check-claims": ["--json"],
    "check-ci": ["--verify-all", "--json"],
    "check-security": ["--scaffold-receipt", "--root", ".", "--json"],
    "plan_lint": ["--source", "auto", "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md"],
}
PROFILE_REPORT_CHECKS = {"check-deps", "check-flags", "check-layers", "check-scope", "check-stack-lock"}


def digest(data):
    return tl.blake3_bytes(data)


def digest_file(path):
    return digest(path.read_bytes())


def canonical(value):
    encoded = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False, allow_nan=False)
    return unicodedata.normalize("NFC", encoded).encode("utf-8")


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def text(path):
    return path.read_text(encoding="utf-8")


def replace_once(value, old, new):
    if value.count(old) != 1:
        raise ValueError(f"expected one mutation anchor: {old!r}")
    return value.replace(old, new, 1)


def replace_file(path, old, new):
    write(path, replace_once(text(path), old, new))


def copy_path(src, dest):
    if src.is_dir():
        shutil.copytree(src, dest, dirs_exist_ok=True)
    else:
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dest)


def paths_under(path):
    if path.is_file():
        return [path]
    if not path.is_dir():
        raise ValueError(f"missing fixture input: {path}")
    return sorted(p for p in path.rglob("*") if p.is_file())


def digest_tree(path):
    return {p.relative_to(path).as_posix(): digest_file(p) for p in paths_under(path)}


def fixture_sources(rows):
    """Disallow an unpinned source even when it is only named in argv."""
    sources = set()
    for row in rows:
        refs = set(row.get("base", {}).values()) | set(row.get("seed", {}).values())
        refs.update(row.get("inputs", []))
        for arg in row["argv"]:
            path = arg.partition("=")[2] if "=" in arg else arg
            if path.startswith(("data/", "docs/", "registries/", "planning/")):
                refs.add(path)
        for ref in refs:
            sources.update(p.relative_to(ROOT).as_posix() for p in paths_under(ROOT / ref))
    return sorted(sources)


def graph_edit(path, operation, seeded):
    graph = json.loads(text(path))
    pkgs = {p["name"]: p for p in graph["packages"]}
    nodes = {n["id"]: n for n in graph["resolve"]["nodes"]}

    def add_edge(owner, target, alias):
        node = nodes[owner["id"]]
        node["deps"].append({
            "name": alias, "pkg": target["id"], "dep_kinds": [{"kind": None, "target": None}],
        })
        # Cargo can emit both representations; the metadata loader checks they agree.
        if "dependencies" in node:
            node["dependencies"].append(target["id"])

    if operation == "feature_edge":
        claim, runtime = pkgs["fpline-claim"], pkgs["fpline-runtime"]
        claim["dependencies"].append({"name": runtime["name"], "kind": None, "optional": True})
        claim["features"]["bd010-edge"] = ["dep:fpline-runtime"] if seeded else []
        nodes[claim["id"]]["features"].append("bd010-edge")
        if seeded:
            add_edge(claim, runtime, "fpline_runtime")
    elif operation == "cycle_edge" and seeded:
        add_edge(pkgs["fpline-claim"], pkgs["fpline-authz"], "fpline_authz")
    elif operation == "second_registry_identity" and seeded:
        sibling = copy.deepcopy(pkgs["asupersync"])
        sibling["id"] = sibling["id"].replace("0.7.0", "0.6.2")
        sibling["version"] = "0.6.2"
        sibling["manifest_path"] = sibling["manifest_path"].replace("asupersync-0.7.0", "asupersync-0.6.2")
        sibling["dependencies"] = []
        graph["packages"].append(sibling)
        graph["resolve"]["nodes"].append({"id": sibling["id"], "deps": [], "features": []})
        add_edge(pkgs["fpline-service"], sibling, "asupersync_alt")
    write(path, tl.canonical_json(graph) + "\n")


def omit_table(source, marker, key, selected):
    parts = source.split(marker)
    filtered = [parts[0]]
    for part in parts[1:]:
        if not part.lstrip().startswith(f'{key} = "{selected}"'):
            filtered.append(part)
    if len(filtered) != len(parts) - 1:
        raise ValueError(f"expected one {key} = {selected!r} row")
    return marker.join(filtered)


def edition_manifest(crate):
    return f'[package]\nname = "{crate}"\nversion = "0.0.1"\nedition = "2024"\npublish = false\n'


def names_fixture(directory, seeded):
    workspace = directory / "workspace"
    seed_manifest = workspace / "crates/fpline-survey-calib/Cargo.toml"
    if not seeded:
        replace_file(seed_manifest, 'name = "fpline-survey-calib"', 'name = "fpline-harvest"')
    write(seed_manifest.parent / "src/lib.rs", "pub fn fixture() {}\n")
    budgets = tomllib.loads(text(ROOT / "registries/budgets.toml"))
    members = []
    for budget in budgets["crate"]:
        if budget["status"] != "active":
            continue
        crate = budget["crate"]
        if budget["layer"] == "satellite":
            # check-names takes a satellite only from satellites/<name>, as its own locked workspace (4e90f904).
            satellite = workspace / "satellites" / crate
            write(satellite / "Cargo.toml", edition_manifest(crate) + "\n[workspace]\n")
            write(satellite / "Cargo.lock", "# This file is automatically @generated by Cargo.\n"
                  "# It is not intended for manual editing.\nversion = 4\n\n"
                  f'[[package]]\nname = "{crate}"\nversion = "0.0.1"\n')
            write(satellite / "src/lib.rs", "pub fn fixture() {}\n")
            continue
        name = "xtask" if crate == "xtask" else f"crates/{crate}"
        members.append(name)
        write(workspace / name / "Cargo.toml", edition_manifest(crate))
        write(workspace / name / "src/lib.rs", "pub fn fixture() {}\n")
    write(workspace / "Cargo.toml", "[workspace]\nresolver = \"3\"\n"
          f"members = {json.dumps(members)}\nexclude = [\"crates/fpline-survey-calib\"]\n")
    copy_path(ROOT / "rust-toolchain.toml", workspace / "rust-toolchain.toml")


def prepare_crate_scan(row, directory):
    workspace = directory / "workspace"
    for rel in ("registries/budgets.toml", "registries/build_profiles.toml", "planning/draft/REGISTRIES.md"):
        copy_path(ROOT / rel, workspace / rel)
    for crate in (workspace / "crates").iterdir():
        write(crate / "Cargo.toml", edition_manifest(crate.name))


def prepare(row, directory, seeded):
    directory.mkdir(parents=True)
    for dest, source in row.get("base", {}).items():
        copy_path(ROOT / source, directory / dest)
    for dest, contents in row.get("edits", {}).items():
        if row.get("operation") != "lint_token":
            write(directory / dest, contents[-1] if seeded else contents[0])
    if seeded:
        for dest, source in row.get("seed", {}).items():
            copy_path(ROOT / source, directory / dest)

    operation = row.get("operation")
    if operation in {"feature_edge", "cycle_edge", "second_registry_identity"}:
        graph_edit(directory / "graph.json", operation, seeded)
        if operation == "feature_edge":
            replace_file(directory / "profiles.toml", '[profile.features]\nfpline-service = ["m0", "projection-fsqlite"]',
                         '[profile.features]\nfpline-claim = ["bd010-edge"]\nfpline-service = ["m0", "projection-fsqlite"]')
        elif operation == "cycle_edge":
            # Admit the edge in both fixture policies so only the seeded graph is cyclic.
            claim = 'crate = "fpline-claim"\nlayer = "K"\nsubsystem = "Plumb"\n'
            replace_file(directory / "budgets.toml", claim + 'main_deps = ["units", "money", "time"]',
                         claim + 'main_deps = ["units", "money", "time", "authz"]')
    elif operation == "retired_crate_name":
        names_fixture(directory, seeded)
    elif operation == "lift_commit" and not seeded:
        path = directory / "workspace/crates/fpline-synth-demo/src/math.rs"
        replace_file(path, "fedcba9876543210fedcba9876543210fedcba98", "0123456789abcdef0123456789abcdef01234567")
    elif operation == "filing_claim" and not seeded:
        replace_file(directory / "workspace/crates/fpline-stamp/src/lib.rs", "env.filing_claim = true;", "let _ = env;")
    elif operation == "retired_alias" and not seeded:
        path = directory / "workspace/crates/fpline-integrity/src/lib.rs"
        # Comments document the original seed. Change its sole code occurrence.
        replace_file(path, "env.return_to_service_authorized = true;", "let _ = env;")
    elif operation == "lint_token" and not seeded:
        clean_token, seeded_token = row["edits"]["doc.md"]
        replace_file(directory / "doc.md", seeded_token, clean_token)
    elif operation == "roster_decision" and seeded:
        replace_file(directory / "roster.toml", 'owner_decision_ref = "odr_open_001_b_fixture_01"\n', "")
    elif operation == "floating_branch" and not seeded:
        graph = json.loads(text(directory / "graph.json"))
        fsqlite = next(p for p in graph["packages"] if p["name"] == "fsqlite")
        rev = fsqlite["source"].rsplit("#", 1)[-1]
        replace_file(directory / "Cargo.toml", 'branch = "main"', f'rev = "{rev}"')
    elif operation == "contract_heading" and seeded:
        replace_file(directory / "CONTRACT.md", "## Known gaps\n", "")
    elif operation == "budget_digest" and seeded:
        replace_file(directory / "digests.blake3", "155a76af", "00000000")
    elif operation == "wrong_lane_target" and seeded:
        path = directory / "lanes.toml"
        source = text(path)
        lanes = {lane["id"]: lane for lane in tomllib.loads(source)["lane"]}
        linux = lanes["L2"]
        darwin_host = lanes["L4"]["dsr_host"]
        # Keep the seeded target and host paired so only L4's required tuple fails.
        old = f'id = "L4"\ntarget = "aarch64-apple-darwin"\nmode = "release"\ndsr_host = "{darwin_host}"'
        new = f'id = "L4"\ntarget = "{linux["target"]}"\nmode = "release"\ndsr_host = "{linux["dsr_host"]}"'
        write(path, replace_once(source, old, new))
    elif operation == "remove_rss" and seeded:
        path = directory / "fuzz.toml"
        write(path, omit_table(text(path), "[[target]]", "target_id", "ferc_rss"))

    if row["check"] in {"check-flags", "check-claims"}:
        prepare_crate_scan(row, directory)



def fixture_pair_inputs(row, directory):
    clean, seeded = directory / "clean", directory / "seeded"
    prepare(row, clean, False)
    prepare(row, seeded, True)
    before, after = digest_tree(clean), digest_tree(seeded)
    delta = {p: [before.get(p), after.get(p)] for p in before.keys() | after.keys()
             if before.get(p) != after.get(p)}
    wanted = set(row.get("seed", {}))
    wanted.update(p for p, values in row.get("edits", {}).items() if len(values) == 2)
    if row.get("operation"):
        wanted.add(OPERATION_PATHS[row["operation"]])
    if not wanted or delta.keys() != wanted:
        raise ValueError(f'{row["name"]}: expected {sorted(wanted)}, changed {sorted(delta)}')
    return tuple({"materialized_fixture": digest(canonical(tree)), "pair_delta": digest(canonical(delta))}
                 for tree in (before, after))


def fixture_args(row, directory):
    return [arg.replace("@/", f"{directory}/") for arg in row["argv"]]


def fixture_directory(path, row, seeded):
    if not isinstance(path, str):
        return None
    directory = Path(path)
    side = "seeded" if seeded else "clean"
    if (not directory.is_absolute() or directory.as_posix() != path or ".." in directory.parts
            or directory.parts[-2:] != (row["name"], side)
            or not directory.parent.parent.name.startswith("fpline-bd010-")):
        return None
    return directory


def step_key(identifier):
    key = identifier.replace("-", "_")
    if not re.fullmatch(r"[a-z0-9_]+", key):
        raise ValueError(f"invalid BD-010 step identifier {identifier!r}")
    return key


def profile_step(profile):
    return f"profiles.{step_key(profile)}"


def live_step(profile, check):
    return f"live.{step_key(profile)}.{step_key(check)}"


def live_args(check, profile):
    return [arg.replace("{profile}", profile) for arg in LIVE[check]]


def command_argv(check, args):
    return [check, *args] if check == "plan_lint" else ["xtask", check, *args]


def executed(record, check, args, exit_code):
    invocation = record["exec"]
    argv = command_argv(check, args)
    return (isinstance(invocation, dict) and type(exit_code) is int
            and invocation["bin"] == argv[0] and invocation["argv"] == argv
            and invocation["outcome"] == "exit_no_envelope" and invocation["exit"] == exit_code)


def git(*args):
    return subprocess.run(
        ["git", "--no-optional-locks", *args], cwd=ROOT, capture_output=True,
        text=True, check=False, timeout=30,
    )


def candidate_identity(compiled_source):
    top = git("rev-parse", "--show-toplevel")
    if top.returncode == 0 and Path(top.stdout.strip()).resolve() == ROOT:
        head = git("rev-parse", "HEAD")
        changed = git("status", "--porcelain", "--untracked-files=normal")
        candidate = head.stdout.strip()
        clean = head.returncode == changed.returncode == 0 and not changed.stdout
        valid = re.fullmatch(r"[0-9a-f]{40}", candidate) is not None
        return candidate, bool(valid and clean and compiled_source in ("", candidate))
    if not (ROOT / ".git").exists() and re.fullmatch(r"[0-9a-f]{40}", compiled_source):
        return compiled_source, True
    return "unbound", False


def text_diagnostic(check, value):
    if check == "check-contract":
        if re.fullmatch(r'missing required §0\.2 contract heading: "known gaps"', value):
            return "missing_contract_heading"
    elif check == "check-budgets":
        if re.fullmatch(r"digests pin mismatch for .*budgets-76th-crate\.toml.*", value):
            return "digests_pin_mismatch"
    else:
        return re.split(r"[: (]", value, maxsplit=1)[0]
    return value


def observation(check, stdout):
    """Project every failure diagnostic using the checker report's own fields."""
    if check == "plan_lint":
        stream = [json.loads(line) for line in stdout.splitlines() if line.strip()]
        summaries = [line["summary"] for line in stream if "summary" in line]
        if len(summaries) != 1:
            raise ValueError("expected one plan_lint summary")
        errors = [{**line, "code": line["check"]} for line in stream if line.get("severity") == "error"]
        return ("FAIL" if errors else "PASS"), errors, []

    report = json.loads(stdout)
    if not isinstance(report, dict):
        raise TypeError("checker report is not an object")
    if check in {"check-layers", "check-scope", "check-deps", "check-stack-lock"} and "profiles" in report:
        findings = [diag for p in report["profiles"] for diag in p.get("diagnostics", [])
                    if diag.get("severity") != "WARN"]
    elif check == "check-contract":
        findings = [{"code": text_diagnostic(check, err)}
                    for item in report["files"] for err in item.get("errors", [])]
    elif check == "check-scaffold":
        findings = ([{"code": text_diagnostic(check, report["diagnostic"])}]
                    if report["status"] == "rejected" else [])
    elif check == "check-cx":
        findings = report["violations"] + report["identity_violations"]
    else:
        findings = report.get("diagnostics", report.get("errors", report.get("violations")))
        if findings is None and check == "check-security":
            # Aggregate launch evidence can put its constituent results in subreports.
            findings = []
        if findings is None:
            raise ValueError(f"{check} report has no diagnostic collection")
        findings = [{"code": text_diagnostic(check, f)} if isinstance(f, str) else f for f in findings]
    verdict = report.get("verdict")
    if verdict is None:
        verdict = {"ok": "PASS", "admitted": "PASS", "rejected": "FAIL"}.get(report.get("status"))
    return verdict, findings, report.get("refusal_codes", [])


def run_lint(args):
    cmd = ["python3", str(PLAN_LINT), *args]
    began = time.monotonic()
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, check=False, timeout=120)
    return proc, {
        "bin": "plan_lint", "bin_digest": digest_file(PLAN_LINT), "argv": ["plan_lint", *args],
        "env": tl.allowlisted_env(), "exit": proc.returncode if proc.returncode >= 0 else None,
        "signal": -proc.returncode if proc.returncode < 0 else None,
        "outcome": "signal" if proc.returncode < 0 else "exit_no_envelope",
        "envelope_digest": None, "envelope_event": None, "anchor_before": None, "anchor_after": None,
        "certs": [],
    }, (time.monotonic() - began) * 1000


def typed(value, expected=False):
    out = {"t": "str", "v": tl.canonical_json(value)}
    if expected:
        out["src"] = "spec:BD-010"
    return out


def project_diagnostics(findings):
    return [finding.get("code", finding.get("check", finding.get("refusal_code"))) for finding in findings]


def matches_row(row, observed, findings, seeded):
    expected = row_oracle(row, seeded)
    projection = {key: observed[key] for key in expected}
    if not isinstance(findings, list) or project_diagnostics(findings) != projection["diagnostics"]:
        return False
    projection["diagnostics"] = sorted(set(projection["diagnostics"]), key=str)
    if projection != expected:
        return False
    if not seeded:
        return True
    return (bool(findings) and len(findings) == row.get("count", len(findings))
            and all(all(f.get(key) == value for key, value in row.get("match", {}).items())
                    for f in findings))


def row_oracle(row, seeded):
    return {
        "exit": row["exit"] if seeded else 0,
        "verdict": "FAIL" if seeded else "PASS",
        "diagnostics": [row["diagnostic"]] if seeded else [],
        "refusals": [row["refusal"]] if seeded and "refusal" in row else [],
    }


class Producer:
    def __init__(self, log, binary, binding):
        self.binary = str(binary)
        self.bin_digest = binding["xtask_digest"]
        self.log = log
        self.writer = tl.TestlogWriter(
            bead="BD-010", repo_root=str(ROOT), script_path=__file__, build_profile="m0",
            start_inputs={
                "bin:xtask": self.bin_digest, "bin:plan_lint": binding["plan_lint_digest"],
                "commit": digest(binding["candidate_commit"].encode()),
                "stack_lock": binding["stack_lock_digest"], "registry": binding["profiles_digest"],
                "fixtures": binding["fixture_manifest_digest"],
                "mutation_library": binding["fixture_manifest_digest"],
                **{k: v for k, v in binding.items() if k.endswith("_digest")},
            },
            git_label=binding["candidate_commit"],
        )

    def run(self, check, args):
        if check == "plan_lint":
            return run_lint(args)
        return tl.run_binary("xtask", self.binary, self.bin_digest, [check, *args], str(ROOT), 180)

    def run_live_step(self, step, check, args, inputs, *, profile=None):
        started = time.monotonic_ns()
        try:
            return self.run(check, args)
        except subprocess.TimeoutExpired as error:
            self.emit(
                step, {"verdict": "TIMEOUT", "timeout_seconds": error.timeout}, False, inputs,
                elapsed=(time.monotonic_ns() - started) / 1_000_000.0, profile=profile, checker=check,
                reason=f"{check} timed out after {error.timeout:g}s",
            )
            return None

    def emit(self, step, outcome, passed, inputs, *, exec_rec=None, elapsed=0, row=None, seeded=False,
             profile=None, checker=None, reason=None, refusal=None):
        event = {"outcome": outcome, "profile": profile}
        fault = None
        identity = None
        if row is not None:
            event["checker"] = row["check"]
            event["trial"] = row["id"]
            identity = f'{row["check"]}:{row["diagnostic"]}'
            if seeded:
                fault = {"class": row["name"], "library": inputs["fixture_manifest"], "trial": row["id"],
                         "control": identity if passed else "missed"}
        elif checker is not None:
            event["checker"] = checker
        self.writer.emit(
            step=step, inputs=inputs, expected=typed(row_oracle(row, seeded), expected=True) if row else None,
            observed=typed(event), cmp_op="eq" if row else "none",
            verdict="PASS" if passed else "FAIL",
            decision=("caught" if passed else "missed") if seeded else ("accepted" if passed else "refused"),
            reason=None if passed else (reason or str(outcome))[:450],
            refusal=refusal, fault=fault, exec_rec=exec_rec, elapsed_ms=elapsed, gate=GATE, stage=STAGE,
            seed={"kind": "fixture", "value": row["name"]} if seeded else None,
        )

    def fixture_side(self, row, directory, inputs, seeded):
        check = row["check"]
        proc, exec_rec, elapsed = self.run(check, fixture_args(row, directory))
        try:
            verdict, diag_rows, refusals = observation(check, proc.stdout)
            diagnostics = project_diagnostics(diag_rows)
            findings = [{"code": code, **{key: item.get(key) for key in row.get("match", {})}}
                        for item, code in zip(diag_rows, diagnostics, strict=True)]
            result = {"exit": proc.returncode, "verdict": verdict,
                      "diagnostics": diagnostics, "refusals": refusals,
                      "findings": findings, "fixture_root": str(directory),
                      "stdout_digest": digest(proc.stdout.encode()), "stderr_digest": digest(proc.stderr.encode())}
            passed = (matches_row(row, result, findings, seeded)
                      and compare_digest(inputs["materialized_fixture"], digest(canonical(digest_tree(directory)))))
            reason = None
        except (KeyError, TypeError, ValueError) as error:
            result = {"exit": proc.returncode, "verdict": "UNREADABLE"}
            passed = False
            reason = f"{error}; {proc.stderr[:240]}"
        observed_refusal = result.get("refusals", [])
        refusal = {"code": observed_refusal[0], "title": REFUSAL_TITLES[observed_refusal[0]]} if (
            len(observed_refusal) == 1 and observed_refusal[0] in REFUSAL_TITLES
        ) else None
        self.emit(
            f'fixture.{row["id"]:02d}.{"seeded" if seeded else "clean"}',
            result, passed, inputs,
            exec_rec=exec_rec, elapsed=elapsed, seeded=seeded, row=row, profile=row.get("profile"),
            reason=reason, refusal=refusal,
        )

    def fixture_pair(self, row, directory, inputs):
        clean, seeded = fixture_pair_inputs(row, directory)
        self.fixture_side(row, directory / "clean", inputs | clean, False)
        self.fixture_side(row, directory / "seeded", inputs | seeded, True)

    def live_profiles(self, declared, inputs):
        execution = self.run_live_step("profiles.activation", "profile-activation", [], inputs)
        if execution is None:
            return []
        proc, exec_rec, elapsed = execution
        try:
            if proc.returncode != 0:
                raise ValueError(proc.stderr or "profile-activation failed")
            activation = json.loads(proc.stdout)
            evidence = validate_activation(declared, activation, inputs["profiles"])
        except (AttributeError, ValueError, KeyError, TypeError) as error:
            self.emit("profiles.activation", {"verdict": "UNVERIFIED"}, False, inputs,
                      exec_rec=exec_rec, elapsed=elapsed, reason=str(error))
            return []

        self.emit("profiles.activation", {"exit": proc.returncode, "report": activation}, True, inputs,
                  exec_rec=exec_rec, elapsed=elapsed)
        profile_inputs = inputs | {"profile_activation": digest(canonical(activation))}
        for profile in evidence:
            profile_id = profile["profile_id"]
            self.emit(profile_step(profile_id), profile, True, profile_inputs, profile=profile_id)
            if profile["verdict"] == "NOT-ACTIVE":
                continue
            for check in LIVE:
                step = live_step(profile_id, check)
                execution = self.run_live_step(step, check, live_args(check, profile_id), profile_inputs,
                                               profile=profile_id)
                if execution is None:
                    continue
                clean, clean_exec, ms = execution
                try:
                    verdict, diagnostics, refusals = observation(check, clean.stdout)
                except (ValueError, KeyError, TypeError):
                    verdict, diagnostics, refusals = "UNREADABLE", [], []
                resolved = None
                if check in PROFILE_REPORT_CHECKS and verdict != "UNREADABLE":
                    try:
                        resolved = resolved_profile_report(check, clean.stdout, profile_id)
                    except (AttributeError, KeyError, TypeError, ValueError):
                        pass
                outcome = {"exit": clean.returncode, "verdict": verdict, "diagnostics": project_diagnostics(diagnostics),
                           "refusals": refusals, "stdout_digest": digest(clean.stdout.encode()), "resolved_profile": resolved}
                self.emit(
                    step, outcome, live_report_passed(check, profile_id, outcome),
                    profile_inputs, exec_rec=clean_exec, elapsed=ms, profile=profile_id, checker=check,
                    reason=clean.stderr[:350] or None,
                )
        return evidence


def resolved_profile_report(check, stdout, profile_id):
    report = json.loads(stdout)
    rows = (report.get("witness") or {}).get("shipped_profiles", []) if check == "check-flags" else report["profiles"]
    profile_key = "profile" if check in {"check-layers", "check-scope"} else "profile_id"
    matches = [r for r in rows if r.get(profile_key) == profile_id]
    if len(matches) != 1:
        return None
    selected = matches[0]
    if selected.get("verdict") not in {"PASS", "WARN"}:
        return None
    bound = {"profile_id": selected[profile_key], "verdict": selected["verdict"]}
    if check == "check-scope":
        return {**bound, "gate_record": selected["gate_record"], "closure_inspection": selected["closure_inspection"]}
    return {**bound, "report_digest": digest(canonical(selected))}


def is_digest(value):
    return isinstance(value, str) and tl.BLAKE3_RE.fullmatch(value) is not None


def live_report_passed(check, profile, outcome):
    verdicts = {"PASS", "WARN", "NOT-ACTIVE"} if check == "check-flags" else {"PASS", "WARN"}
    if (outcome.get("exit") != 0 or outcome.get("verdict") not in verdicts
            or not isinstance(outcome.get("diagnostics"), list) or outcome.get("refusals") != []
            or not is_digest(outcome.get("stdout_digest"))):
        return False
    resolved = outcome.get("resolved_profile")
    if check not in PROFILE_REPORT_CHECKS:
        return resolved is None
    if (not isinstance(resolved, dict) or resolved.get("profile_id") != profile
            or resolved.get("verdict") not in {"PASS", "WARN"}):
        return False
    if check != "check-scope":
        return is_digest(resolved.get("report_digest"))
    gate, closure = resolved.get("gate_record"), resolved.get("closure_inspection")
    return (isinstance(gate, dict) and gate.get("gate_id") == GATE and gate.get("selected_branch") == profile
            and gate.get("verdict") == resolved["verdict"] and isinstance(closure, dict)
            and closure.get("frankensim_violations") == 0 and isinstance(closure.get("covered_dependencies"), list))


def profile_manifest_digest(raw):
    """Mirror the manifest representation from xtask/src/check_deps.rs."""
    manifest = tomllib.loads(raw.decode("utf-8"))
    profiles = []
    for row in sorted(manifest["profile"], key=lambda profile: profile["id"]):
        profile = {key: row[key] for key in ("id", "milestone", "target_triple")}
        for key in ("binaries", "edge_classes_allowed", "fallbacks"):
            profile[key] = sorted(row[key])
        profile["features"] = {package: sorted(set(features)) for package, features in row["features"].items()}
        process = {}
        for binary, spec in row["process"].items():
            defaults = {"role": "service", "package": binary, "uses_runtime": True, "satellite": False}
            fields = {"os_user": spec["os_user"]}
            for key, default in defaults.items():
                value = spec.get(key)
                fields[key] = value if type(value) is type(default) else default
            process[binary] = fields
        profile["process"] = process
        profiles.append(profile)
    # xtask sorts JSON keys and preserves the input Unicode code points.
    encoded = json.dumps({"schema": manifest["schema"], "profiles": profiles},
                         sort_keys=True, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    return digest(encoded.encode("utf-8"))


def validate_activation(declared, activation, pinned_profiles):
    raw = PROFILES.read_bytes()
    reported = activation.get("manifest_digest")
    if (not is_digest(reported) or not compare_digest(digest(raw), pinned_profiles)
            or not compare_digest(reported, profile_manifest_digest(raw))):
        raise ValueError("profile-activation report disagrees with the pinned manifest digest")
    profiles = activation["profiles"]
    if sorted(p["profile_id"] for p in profiles) != sorted(declared):
        raise ValueError("profile-activation report disagrees with the declared roster")
    for row in profiles:
        if row["verdict"] == "NOT-ACTIVE":
            if (not isinstance(row["activation"], dict)
                    or not (row["activation"].get("missing_packages") or row["activation"].get("missing_features"))
                    or not compare_digest(row["activation_digest"] or "", digest(canonical(row["activation"])))
                    or not row["reason"].startswith("NOT-ACTIVE " + row["profile_id"] + ": ")):
                raise ValueError(f"inactive row lacks lock-grounded activation proof: {row['profile_id']}")
        elif row["verdict"] != "ACTIVE" or any(
            row[k] is not None for k in ("activation", "activation_digest", "reason")
        ):
            raise ValueError(f"unrecognized profile activation for {row['profile_id']}")
    return sorted(profiles, key=lambda r: r["profile_id"])



def read_evidence(record):
    return json.loads(record["observed"]["v"])


def gate_inputs(binding):
    return {"commit": digest(binding["candidate_commit"].encode()), "rule": binding["rule_digest"],
            "profiles": binding["profiles_digest"], "fixture_manifest": binding["fixture_manifest_digest"],
            "oracle": binding["oracle_manifest_digest"]}


def reconstruct_live(by_step, declared, inputs):
    activation = by_step.get("profiles.activation")
    if (activation is None or activation["verdict"] != "PASS" or activation["inputs"] != inputs
            or not executed(activation, "profile-activation", [], 0)):
        return [], [], (0, 0, 0), False
    outcome = read_evidence(activation)["outcome"]
    if outcome.get("exit") != 0:
        return [], [], (0, 0, 0), False
    report = outcome.get("report")
    try:
        profiles = validate_activation(declared, report, inputs["profiles"])
    except (AttributeError, KeyError, TypeError, ValueError):
        return [], [], (0, 0, 0), False

    profile_inputs = inputs | {"profile_activation": digest(canonical(report))}
    profile_binding = canonical(profile_inputs)
    expected_steps = set()
    resolved = []
    ran = passed = 0
    proofs_match = True
    for profile in profiles:
        profile_id = profile["profile_id"]
        step = profile_step(profile_id)
        expected_steps.add(step)
        record = by_step.get(step)
        proof_matches = (record is not None and record["verdict"] == "PASS" and record["exec"] is None
                         and compare_digest(canonical(record["inputs"]), profile_binding)
                         and read_evidence(record) == {"outcome": profile, "profile": profile_id})
        proofs_match &= proof_matches
        if profile["verdict"] == "NOT-ACTIVE":
            continue
        profile_passes = 0
        for check in LIVE:
            step = live_step(profile_id, check)
            expected_steps.add(step)
            record = by_step.get(step)
            if not proof_matches or record is None:
                continue
            event = read_evidence(record)
            outcome = event["outcome"]
            if not executed(record, check, live_args(check, profile_id), outcome.get("exit")):
                continue
            ran += 1
            profile_passes += (record["verdict"] == "PASS" and compare_digest(canonical(record["inputs"]), profile_binding)
                               and event["profile"] == profile_id and event.get("checker") == check
                               and live_report_passed(check, profile_id, outcome))
        passed += profile_passes
        if profile_passes == len(LIVE):
            resolved.append(profile_id)
    planned = sum(step.startswith("live.") for step in expected_steps)
    actual_steps = {step for step in by_step if step.startswith(("profiles.", "live."))} - {"profiles.activation"}
    return profiles, resolved, (planned, ran, passed), proofs_match and expected_steps == actual_steps and passed == planned


def evidence_pack(rows, records, binding, declared, log_digest, trace_digest):
    """Build the only eligible verdict from validated log events and current bindings."""
    by_step = {r["step"]: r for r in records}
    if len(by_step) != len(records):
        raise ValueError("duplicate evidence step")
    inputs = gate_inputs(binding)
    if not compare_digest(by_step["run.start"]["inputs"]["commit"], inputs["commit"]):
        raise ValueError("candidate mismatch")
    for field, expected in binding.items():
        if field.endswith("_digest") and by_step["run.start"]["inputs"].get(field) != expected:
            raise ValueError(f"run binding mismatch: {field}")

    def counted_fixture(row, record, expected_inputs, seeded):
        if record is None or record["verdict"] != "PASS" or record["inputs"] != expected_inputs:
            return False
        event = read_evidence(record)
        outcome = event["outcome"]
        directory = fixture_directory(outcome.get("fixture_root"), row, seeded)
        return (
            event["checker"] == row["check"]
            and event["trial"] == row["id"] and event["profile"] == row.get("profile")
            and directory is not None and executed(record, row["check"], fixture_args(row, directory), outcome["exit"])
            and record["expected"] == typed(row_oracle(row, seeded), expected=True)
            and matches_row(row, outcome, outcome["findings"], seeded)
            and (not seeded or (record["fault"] or {}).get("control") == f'{row["check"]}:{row["diagnostic"]}')
        )

    replay = Path(tempfile.mkdtemp(prefix="fpline-bd010-replay-"))
    measures = []
    for row in sorted(rows, key=lambda r: r["id"]):
        first = by_step.get(f'fixture.{row["id"]:02d}.clean')
        second = by_step.get(f'fixture.{row["id"]:02d}.seeded')
        clean = seeded = False
        if any(record is not None and record["verdict"] == "PASS" for record in (first, second)):
            clean_inputs, seeded_inputs = fixture_pair_inputs(row, replay / row["name"])
            clean = counted_fixture(row, first, inputs | clean_inputs, False)
            seeded = counted_fixture(row, second, inputs | seeded_inputs, True)
        measures.append({"id": row["id"], "checker": row["check"], "seed": row["name"],
                         "control": f'{row["check"]}:{row["diagnostic"]}' if seeded else "missed",
                         "clean": clean, "detected": clean and seeded})

    profile_rows, resolved, (planned, live_total, live_passed), live_valid = reconstruct_live(by_step, declared, inputs)
    caught = sum(r["detected"] for r in measures)
    clean_count = sum(r["clean"] for r in measures)
    run_status = by_step["run.end"]["verdict"]
    if caught != len(rows) or clean_count != len(rows) or not live_valid or run_status == "FAIL":
        verdict = "FAIL"
    elif run_status != "PASS" or planned == 0:
        verdict = "NOT-RUN"
    else:
        verdict = "PASS"
    return {
        "schema": "fpline.gate_scope_pack/1",
        "gate_id": GATE, "stage": STAGE, "acceptance_class": "pass",
        "verdict": verdict, **binding,
        "anchor_digest": digest(canonical(binding)),
        "run_id": by_step["run.start"]["run_id"], "log_digest": log_digest, "trace_digest": trace_digest,
        "denominators": {
            "rows_seeded": sum(f'fixture.{r["id"]:02d}.seeded' in by_step for r in rows),
            "rows_required": len(rows), "rows_detected": caught,
            "fixture_controls_run": sum(f'fixture.{r["id"]:02d}.clean' in by_step for r in rows),
            "fixture_controls_passed": clean_count,
            "live_controls_required": planned, "live_controls_run": live_total, "live_controls_passed": live_passed,
        },
        "declared_profiles": sorted(declared),
        "resolved_profiles": resolved,
        "profile_evidence": profile_rows, "rows": measures,
    }


def verify_pack(pack, raw_log, log_path, rows, binding, declared):
    pins = {"xtask": binding["xtask_digest"], "plan_lint": binding["plan_lint_digest"]}
    digests = tl.validate_log_bytes(raw_log, expected_bead="BD-010", expected_bin_digests=pins, log_path=log_path)
    records = [json.loads(line) for line in raw_log.splitlines()]
    if pack != evidence_pack(rows, records, binding, declared, *digests):
        raise ValueError("GATE-SCOPE-01 pack disagrees with the bound run")


def assert_admission_controls(pack, raw_log, log_path, rows, binding, declared):
    def rejects(changed_pack, changed_log=raw_log, changed_binding=binding, changed_profiles=declared):
        try:
            verify_pack(changed_pack, changed_log, log_path, rows, changed_binding, changed_profiles)
        except (AssertionError, ValueError):
            return
        raise AssertionError("mutated BD-010 evidence was admitted")

    # Matrix ordering does not affect the normalized result.
    verify_pack(pack, raw_log, log_path, list(reversed(rows)), binding, declared)
    rejects(pack, changed_binding={**binding, "candidate_commit": "0" * 40})
    rejects(pack, changed_binding={**binding, "rule_digest": digest(b"shifted rule")})
    rejects(pack, changed_profiles=[*declared, "stale-extra-profile"])
    rejects(pack, changed_log=raw_log.replace(b'"bead":"BD-010"', b'"bead":"BD-001"', 1))
    forged = {**pack, "denominators": {**pack["denominators"],
                                    "rows_detected": (pack["denominators"]["rows_detected"] + 1) % (len(rows) + 1)}}
    rejects(forged)


def reconstruction_controls(rows):
    """Exercise the writer and verifier with structural controls, without running a checker."""
    from unittest.mock import patch

    work = Path(tempfile.mkdtemp(prefix="fpline-bd010-self-test-"))
    declared = declared_profiles()
    binding = material_binding(rows, "0" * 40, Path(__file__))
    inputs = gate_inputs(binding)
    pins = {name: binding[f"{name}_digest"] for name in ("xtask", "plan_lint")}
    base = Producer(work / "fixtures.ndjson", Path(__file__), binding)
    manifest_digest = profile_manifest_digest(PROFILES.read_bytes())

    def execution(check, args, code):
        argv = command_argv(check, args)
        return {"bin": argv[0], "bin_digest": pins[argv[0]], "argv": argv, "exit": code,
                "env": {}, "signal": None, "outcome": "exit_no_envelope", "envelope_digest": None,
                "envelope_event": None, "anchor_before": None, "anchor_after": None, "certs": []}

    for row in rows:
        directory = work / row["name"]
        for seeded, measured in enumerate(fixture_pair_inputs(row, directory)):
            side = "seeded" if seeded else "clean"
            location = directory / side
            outcome = row_oracle(row, seeded)
            outcome["findings"] = ([{"code": row["diagnostic"], **row.get("match", {})}] * row.get("count", 1)
                                   if seeded else [])
            outcome["diagnostics"] = project_diagnostics(outcome["findings"])
            outcome["fixture_root"] = str(location)
            base.emit(f'fixture.{row["id"]:02d}.{side}', outcome, True, inputs | measured,
                      row=row, seeded=seeded, profile=row.get("profile"),
                      exec_rec=execution(row["check"], fixture_args(row, location), outcome["exit"]))

    def profile_control(name, active, *, missing_execs=False, manifest_claim=manifest_digest):
        producer = copy.deepcopy(base)
        missing = {"missing_packages": ["fixture-package"], "missing_features": []}
        profiles = [{"profile_id": profile, "verdict": "ACTIVE" if profile in active else "NOT-ACTIVE",
                     "activation": None if profile in active else missing,
                     "activation_digest": None if profile in active else digest(canonical(missing)),
                     "reason": None if profile in active else f"NOT-ACTIVE {profile}: fixture package missing"}
                    for profile in declared]
        report = {"manifest_digest": manifest_claim, "profiles": profiles}
        if not missing_execs:
            producer.emit("profiles.activation", {"exit": 0, "report": report}, True, inputs,
                          exec_rec=execution("profile-activation", [], 0))
        profile_inputs = inputs | {"profile_activation": digest(canonical(report))}
        for profile in profiles:
            profile_id = profile["profile_id"]
            producer.emit(profile_step(profile_id), profile, True, profile_inputs, profile=profile_id)
            if profile_id not in active:
                continue
            for check in LIVE:
                resolved = None
                if check in PROFILE_REPORT_CHECKS:
                    resolved = {"profile_id": profile_id, "verdict": "PASS", "report_digest": digest(b"fixture")}
                if check == "check-scope":
                    resolved["gate_record"] = {"gate_id": GATE, "selected_branch": profile_id, "verdict": "PASS"}
                    resolved["closure_inspection"] = {"covered_dependencies": [], "frankensim_violations": 0}
                result = {"exit": 0, "verdict": "PASS", "stdout_digest": digest(b"fixture"),
                          "diagnostics": [], "refusals": [], "resolved_profile": resolved}
                exec_rec = execution(check, live_args(check, profile_id), 0)
                if missing_execs:
                    result, exec_rec = {"verdict": "UNREADABLE"}, None
                producer.emit(live_step(profile_id, check), result, True, profile_inputs,
                              exec_rec=exec_rec, profile=profile_id, checker=check)
        log = work / f"{name}.ndjson"
        summary = producer.writer.finish_and_write(str(log))
        pack = evidence_pack(rows, producer.writer.records, binding, declared,
                             summary["log_digest"], summary["trace_digest"])
        return log, pack, producer.writer.records

    log, pack, records = profile_control("full-roster", declared)
    assert pack["verdict"] == "PASS" and pack["denominators"]["live_controls_passed"] == len(declared) * len(LIVE)
    verify_pack(pack, log.read_bytes(), log, rows, binding, declared)
    assert profile_control("all-inactive", [])[1]["verdict"] == "NOT-RUN"
    missing = profile_control("unreadable-without-executions", declared[:1], missing_execs=True)[1]
    assert missing["verdict"] == "FAIL" and missing["denominators"]["live_controls_passed"] == 0

    # Inject a timeout at the subprocess boundary and exercise the real traversal and replay.
    timeout_producer = copy.deepcopy(base)
    active_profiles = sorted(declared)
    activation = {"manifest_digest": manifest_digest, "profiles": [
        {"profile_id": profile, "verdict": "ACTIVE", "activation": None,
         "activation_digest": None, "reason": None} for profile in active_profiles
    ]}
    timeout_checks = {check: LIVE[check] for check in ("check-security", "check-lifts")}
    timeout_step = live_step(active_profiles[0], "check-security")
    security_runs = 0

    def run_control(check, args):
        nonlocal security_runs
        if check == "check-security":
            security_runs += 1
            if security_runs == 1:
                raise subprocess.TimeoutExpired(command_argv(check, args), 180, output=b"partial output",
                                                stderr=b"partial stderr")
        report = activation if check == "profile-activation" else {"verdict": "PASS", "diagnostics": []}
        stdout = canonical(report).decode("utf-8")
        return subprocess.CompletedProcess(command_argv(check, args), 0, stdout, ""), execution(check, args, 0), 0

    with patch.dict(LIVE, timeout_checks, clear=True), patch.object(timeout_producer, "run", side_effect=run_control):
        timeout_producer.live_profiles(declared, inputs)
        timeout_log = work / "checker-timeout.ndjson"
        summary = timeout_producer.writer.finish_and_write(str(timeout_log))
        timed_pack = evidence_pack(rows, timeout_producer.writer.records, binding, declared,
                                   summary["log_digest"], summary["trace_digest"])
        verify_pack(timed_pack, timeout_log.read_bytes(), timeout_log, rows, binding, declared)
    live_records = [r for r in timeout_producer.writer.records if r["step"].startswith("live.")]
    assert [r["step"] for r in live_records] == [
        live_step(profile, check) for profile in active_profiles for check in timeout_checks
    ]
    timed_out = live_records[0]
    assert timed_out["step"] == timeout_step and timed_out["verdict"] == "FAIL"
    assert all(r["verdict"] == "PASS" for r in live_records[1:])
    assert timed_out["exec"] is None and timed_out["elapsed_ms"] >= 0
    assert timed_out["reason"] == "check-security timed out after 180s"
    assert read_evidence(timed_out) == {
        "checker": "check-security", "profile": active_profiles[0],
        "outcome": {"verdict": "TIMEOUT", "timeout_seconds": 180},
    }
    assert timed_pack["verdict"] == "FAIL"
    assert timed_pack["denominators"]["live_controls_passed"] == len(live_records) - 1

    def reject_claimed_pass(raw, raw_digest, trace, path):
        claimed_pass = pack | {"log_digest": raw_digest, "trace_digest": trace}
        try:
            verify_pack(claimed_pass, raw, path, rows, binding, declared)
        except ValueError as error:
            assert str(error) == "GATE-SCOPE-01 pack disagrees with the bound run"
        else:
            raise AssertionError("BD-010 replay accepted a tampered PASS claim")

    # Rebuild the dependent profile bindings and valid FMT log around the wrong claim.
    wrong_log, wrong_pack, _ = profile_control("zero-manifest-digest", declared, manifest_claim="blake3:" + "0" * 64)
    assert wrong_pack["verdict"] == "FAIL" and wrong_pack["denominators"]["live_controls_passed"] == 0
    reject_claimed_pass(wrong_log.read_bytes(), wrong_pack["log_digest"], wrong_pack["trace_digest"], wrong_log)

    def reject_tamper(step, field, value):
        altered = copy.deepcopy(records)
        record = next(r for r in altered if r["step"] == step)
        if field == "argv":
            record["exec"]["argv"] = value
        elif field == "exec":
            record["exec"] = value
        elif field in record["inputs"]:
            record["inputs"][field] = value
            record["inputs_digest"] = digest(tl.canonical_json(record["inputs"]).encode())
        else:
            event = read_evidence(record)
            event["outcome"][field] = value
            record["observed"] = typed(event)
        raw = ("\n".join(tl.canonical_json(record) for record in altered) + "\n").encode()
        raw_digest, trace = tl.validate_log_bytes(raw, expected_bead="BD-010", expected_bin_digests=pins)
        reject_claimed_pass(raw, raw_digest, trace, log)

    reject_tamper("fixture.06.seeded", "argv", ["xtask", "check-deps", "--wrong-profile-and-root"])
    reject_tamper("fixture.06.seeded", "findings", [])
    reject_tamper("fixture.06.seeded", "pair_delta", digest(b"wrong delta"))
    reject_tamper("fixture.06.clean", "materialized_fixture", digest(b"wrong fixture"))
    reject_tamper(live_step(declared[0], "check-security"), "argv", ["xtask", "check-security"])
    reject_tamper(live_step(declared[0], "check-security"), "exec", None)
    reject_tamper(live_step(declared[0], "check-security"), "verdict", "UNREADABLE")
    reject_tamper(live_step(declared[0], "check-scope"), "resolved_profile", None)
    print(f"BD-010 reconstruction controls passed ({len(declared)} profiles, {len(LIVE)} live commands per profile)")


def profile_report_adapter_controls():
    def outcome(check, rows):
        stdout = canonical({"check": check, "evidence_class": "live", "verdict": "PASS", "profiles": rows})
        return {"exit": 0, "verdict": "PASS", "diagnostics": [], "refusals": [],
                "stdout_digest": digest(stdout), "resolved_profile": resolved_profile_report(check, stdout, "m0")}

    for check, fields in (
        ("check-layers", {"packages_checked": 10, "edges_checked": 15}),
        ("check-scope", {"crates": [], "gate_record": {"gate_id": GATE, "selected_branch": "m0", "verdict": "PASS"},
                         "closure_inspection": {"frankensim_violations": 0, "covered_dependencies": []}}),
    ):
        row = {"profile": "m0", "verdict": "PASS", "milestone": "M0", "invocation": "cargo metadata --locked",
               "diagnostics": [], **fields}

        positive = outcome(check, [row])
        assert live_report_passed(check, "m0", positive), check
        expected = {"profile_id": "m0", "verdict": "PASS"}
        if check == "check-scope":
            expected.update(gate_record=row["gate_record"], closure_inspection=row["closure_inspection"])
        else:
            expected["report_digest"] = digest(canonical(row))
        assert positive["resolved_profile"] == expected, check

        for case, rows in (
            ("wrong profile", [{**row, "profile": "m0-kill-fsql"}]),
            ("missing row", []),
            ("duplicate rows", [row, row]),
            ("duplicate with a failing row", [row, {**row, "verdict": "FAIL"}]),
        ):
            rejected = outcome(check, rows)
            assert rejected["resolved_profile"] is None, (check, case)
            assert not live_report_passed(check, "m0", rejected), (check, case)


def self_test():
    rows = load_matrix()
    assert canonical({"revision": "abc", "profiles": []}) == canonical({"profiles": [], "revision": "abc"})
    for row in rows:
        observed = row_oracle(row, True)
        findings = [{"code": row["diagnostic"], **row.get("match", {})}] * row.get("count", 1)
        observed["diagnostics"] = project_diagnostics(findings)
        assert matches_row(row, observed, findings, True), row["name"]
        assert matches_row(row, row_oracle(row, False), [], False), row["name"]
        assert not matches_row(row, {**observed, "diagnostics": ["wrong_control"]}, findings, True)
        assert not matches_row(row, {**observed, "diagnostics": [row["diagnostic"], "stack_lock"]}, findings, True)
        assert not matches_row(row, {**observed, "exit": 1 if row["exit"] == 8 else 8}, findings, True)
    profile_report_adapter_controls()
    reconstruction_controls(rows)


def load_matrix():
    matrix = json.loads(text(MATRIX))
    rows = matrix["rows"]
    if matrix["schema"] != "fpline.bd010_matrix/1":
        raise ValueError("unsupported BD-010 matrix")
    if sorted(row["id"] for row in rows) != list(range(1, 29)) or len({r["name"] for r in rows}) != len(rows):
        raise ValueError("BD-010 matrix must uniquely cover the 23 specified and five added rows")
    # Downstream M0 gate checks owned by later beads (BD-240/BD-097/BD-066/BD-049),
    # intentionally outside the 28-row GATE-SCOPE-01 bootstrap/workspace matrix.
    non_scope_checks = {"check-closure", "check-facts", "check-quotes", "check-sources"}
    cli = set(re.findall(r'Command\s*\{\s*name:\s*"(check-[a-z-]+)"', text(ROOT / "xtask/src/main.rs")))
    missing_exempt = sorted(non_scope_checks - cli)
    if missing_exempt:
        raise ValueError(f"BD-010 stale non-scope xtask exemptions: {missing_exempt}")
    scope_cli = cli - non_scope_checks
    controls = {row["check"] for row in rows}
    if scope_cli | {"plan_lint"} != controls or set(LIVE) != controls:
        raise ValueError(f"BD-010 matrix/CLI roster drift: {sorted(controls ^ (scope_cli | {'plan_lint'}))}")
    if len({step_key(check) for check in controls}) != len(controls):
        raise ValueError("BD-010 checks collide in the testlog step namespace")
    return rows


def declared_profiles():
    declared = [p["id"] for p in tomllib.loads(text(PROFILES))["profile"]]
    steps = {profile_step(profile) for profile in declared}
    if not declared or len(steps) != len(declared) or steps & {"profiles.activation", "profiles.execution"}:
        raise ValueError("expected a unique nonempty BuildProfile step roster")
    return declared


def material_binding(rows, candidate, binary):
    sources = fixture_sources(rows)
    expected = json.loads(text(PINS))
    pinned_sources = [p for p in sources if p.startswith("data/")]
    if sorted(expected) != pinned_sources:
        raise ValueError("BD-010 fixture pins and referenced fixture files disagree")
    observed = {p: digest_file(ROOT / p) for p in sources}
    for path, pinned in expected.items():
        if observed[path] != pinned:
            raise ValueError(f"BD-010 fixture pin mismatch: {path}")
    rules = (
        "COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md", "deny.toml", ".github/workflows/ci.yml",
        "registries/budgets.toml", "registries/build_profiles.toml", "registries/lifts.toml",
        "planning/draft/REGISTRIES.md", "docs/delivery/lanes.toml", "docs/delivery/roster.toml",
    )
    return {
        "candidate_commit": candidate, "xtask_digest": digest_file(binary),
        "plan_lint_digest": digest_file(PLAN_LINT), "stack_lock_digest": digest_file(ROOT / "franken-stack.lock"),
        "threshold_digest": digest_file(ROOT / "registries/budgets.toml"),
        "profiles_digest": digest_file(PROFILES), "fixture_manifest_digest": digest(canonical(observed)),
        "rule_digest": digest(canonical({p: digest_file(ROOT / p) for p in rules})),
        "acceptance_class_digest": digest(canonical({"class": "pass", "gate": GATE, "stage": STAGE})),
        "oracle_manifest_digest": digest_file(MATRIX),
        "producer_digest": digest_file(Path(__file__)),
        "verifier_digest": digest_file(Path(tl.__file__)),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--log", type=Path)
    parser.add_argument("--xtask", type=Path)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if args.log is None or args.xtask is None:
        parser.error("--log and --xtask are required for execution")
    output = args.log.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    rows = load_matrix()
    declared = declared_profiles()
    candidate, candidate_verified = candidate_identity(os.getenv("FPLINE_BD010_BUILD_SOURCE", ""))
    binding = material_binding(rows, candidate, args.xtask.resolve())
    producer = Producer(output, args.xtask.resolve(), binding)
    inputs = gate_inputs(binding)
    producer.emit("candidate.identity", {"candidate_commit": candidate}, candidate_verified, inputs,
                  reason="candidate source is dirty or lacks a matching commit identity")
    work = Path(tempfile.mkdtemp(prefix="fpline-bd010-", dir=output.parent))
    for row in sorted(rows, key=lambda r: r["id"]):
        try:
            producer.fixture_pair(row, work / row["name"], inputs)
        except (OSError, KeyError, TypeError, ValueError, subprocess.TimeoutExpired) as error:
            producer.emit(f'fixture.{row["id"]:02d}.setup', {"verdict": "NOT-RUN"}, False, inputs, reason=str(error))
    try:
        producer.live_profiles(declared, inputs)
    except OSError as error:
        producer.emit("profiles.execution", {"verdict": "NOT-RUN"}, False, inputs, reason=str(error))

    log_summary = producer.writer.finish_and_write(str(output))
    pack = evidence_pack(rows, producer.writer.records, binding, declared,
                         log_summary["log_digest"], log_summary["trace_digest"])
    raw_log = output.read_bytes()
    verify_pack(pack, raw_log, output, rows, binding, declared)
    assert_admission_controls(pack, raw_log, output, rows, binding, declared)
    packed = canonical(pack) + b"\n"
    pack_digest = digest(packed)
    pack_path = output.with_name(pack_digest.replace(":", "-") + ".gate-scope.json")
    with pack_path.open("xb") as handle:
        handle.write(packed)
    print(tl.canonical_json({"gate_record": pack, "pack_digest": pack_digest,
                             "pack_path": str(pack_path), "log_path": str(output)}))
    return int(pack["verdict"] == "FAIL" or log_summary["verdict"] != "PASS")


if __name__ == "__main__":
    raise SystemExit(main())
