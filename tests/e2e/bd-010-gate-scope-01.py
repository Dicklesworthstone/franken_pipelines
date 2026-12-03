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
        nodes[owner["id"]]["deps"].append({
            "name": alias, "pkg": target["id"], "dep_kinds": [{"kind": None, "target": None}],
        })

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
        replace_file(path, 'id = "L4"\ntarget = "aarch64-apple-darwin"', 'id = "L4"\ntarget = "x86_64-unknown-linux-gnu"')
    elif operation == "remove_rss" and seeded:
        path = directory / "fuzz.toml"
        write(path, omit_table(text(path), "[[target]]", "target_id", "ferc_rss"))

    if row["check"] in {"check-flags", "check-claims"}:
        prepare_crate_scan(row, directory)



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
    projection["diagnostics"] = sorted(set(projection["diagnostics"]), key=str)
    if projection != expected:
        return False
    if not seeded:
        return True
    return (len(findings) == row.get("count", len(findings))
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
                **{k: v for k, v in binding.items() if k.endswith("_digest")},
            },
            git_label=binding["candidate_commit"],
        )

    def run(self, check, args):
        if check == "plan_lint":
            return run_lint(args)
        return tl.run_binary("xtask", self.binary, self.bin_digest, [check, *args], str(ROOT), 180)

    def emit(self, step, outcome, passed, inputs, *, exec_rec=None, elapsed=0, row=None, seeded=False,
             profile=None, reason=None, refusal=None):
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
        args = [arg.replace("@/", str(directory) + "/") for arg in row["argv"]]
        before = digest_tree(directory)
        proc, exec_rec, elapsed = self.run(check, args)
        diag_rows = []
        try:
            verdict, diag_rows, refusals = observation(check, proc.stdout)
            result = {"exit": proc.returncode, "verdict": verdict,
                      "diagnostics": project_diagnostics(diag_rows), "refusals": refusals,
                      "findings": [{key: f.get(key) for key in row.get("match", {})} for f in diag_rows],
                      "stdout_digest": digest(proc.stdout.encode()), "stderr_digest": digest(proc.stderr.encode())}
            passed = matches_row(row, result, diag_rows, seeded) and before == digest_tree(directory)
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
            result, passed, {**inputs, "materialized_fixture": digest(canonical(before))},
            exec_rec=exec_rec, elapsed=elapsed, seeded=seeded, row=row, profile=row.get("profile"),
            reason=reason, refusal=refusal,
        )

    def fixture_pair(self, row, directory, inputs):
        clean = directory / "clean"
        seeded = directory / "seeded"
        prepare(row, clean, False)
        prepare(row, seeded, True)
        clean_tree, seeded_tree = digest_tree(clean), digest_tree(seeded)
        delta = {p: [clean_tree.get(p), seeded_tree.get(p)] for p in clean_tree.keys() | seeded_tree.keys()
                 if clean_tree.get(p) != seeded_tree.get(p)}
        wanted = set(row.get("seed", {}))
        wanted.update(path for path, values in row.get("edits", {}).items() if len(values) == 2)
        if row.get("operation"):
            wanted.add(OPERATION_PATHS[row["operation"]])
        if not wanted or delta.keys() != wanted:
            raise ValueError(f'{row["name"]}: expected {sorted(wanted)}, changed {sorted(delta)}')
        pair_inputs = {**inputs, "pair_delta": digest(canonical(delta))}
        self.fixture_side(row, clean, pair_inputs, False)
        self.fixture_side(row, seeded, pair_inputs, True)

    def live_profiles(self, declared, inputs):
        proc, exec_rec, elapsed = self.run("profile-activation", [])
        try:
            if proc.returncode != 0:
                raise ValueError(proc.stderr or "profile-activation failed")
            activation = json.loads(proc.stdout)
            evidence = validate_activation(declared, activation)
        except (ValueError, KeyError, TypeError) as error:
            self.emit("profiles.activation", {"verdict": "UNVERIFIED"}, False, inputs,
                      exec_rec=exec_rec, elapsed=elapsed, reason=str(error))
            return []

        proof_digest = digest(proc.stdout.encode())
        for profile in evidence:
            profile_id = profile["profile_id"]
            profile_inputs = {**inputs, "profile_activation": proof_digest}
            self.emit(f"profiles.{profile_id}", profile, True, profile_inputs, exec_rec=exec_rec,
                      elapsed=elapsed, profile=profile_id)
            if profile["verdict"] == "NOT-ACTIVE":
                continue
            for check, argv in LIVE.items():
                args = [arg.replace("{profile}", profile_id) for arg in argv]
                clean, clean_exec, ms = self.run(check, args)
                try:
                    verdict, diagnostics, refusals = observation(check, clean.stdout)
                except (ValueError, KeyError, TypeError):
                    verdict, diagnostics, refusals = "UNREADABLE", [], []
                pass_verdicts = {"PASS", "WARN", "NOT-ACTIVE"} if check == "check-flags" else {"PASS", "WARN"}
                passed = clean.returncode == 0 and verdict in pass_verdicts and not refusals
                profile_observations = None
                if passed and check in {"check-deps", "check-flags", "check-layers", "check-scope", "check-stack-lock"}:
                    try:
                        profile_observations = resolved_profile_report(check, clean.stdout, profile_id)
                    except (KeyError, TypeError, ValueError):
                        profile_observations = None
                    passed = profile_observations is not None
                self.emit(
                    f"live.{profile_id}.{check}",
                    {"exit": clean.returncode, "verdict": verdict, "diagnostics": project_diagnostics(diagnostics),
                     "stdout_digest": digest(clean.stdout.encode()), "resolved_profile": profile_observations},
                    passed, profile_inputs, exec_rec=clean_exec, elapsed=ms,
                    profile=profile_id, reason=clean.stderr[:350] or None,
                )
        return evidence


def resolved_profile_report(check, stdout, profile_id):
    report = json.loads(stdout)
    rows = (report.get("witness") or {}).get("shipped_profiles", []) if check == "check-flags" else report["profiles"]
    matches = [r for r in rows if r.get("profile_id") == profile_id and r.get("verdict") in {"PASS", "WARN"}]
    if len(matches) != 1:
        return None
    selected = matches[0]
    if check == "check-scope":
        return {k: selected[k] for k in ("profile_id", "verdict", "gate_record", "closure_inspection")}
    return {"profile_id": selected["profile_id"], "verdict": selected["verdict"],
            "report_digest": digest(canonical(selected))}


def validate_activation(declared, activation):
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


def evidence_pack(rows, records, binding, declared, log_digest, trace_digest):
    """Build the only eligible verdict from validated log events and current bindings."""
    by_step = {r["step"]: r for r in records}
    if len(by_step) != len(records):
        raise ValueError("duplicate evidence step")
    if not compare_digest(by_step["run.start"]["inputs"]["commit"], digest(binding["candidate_commit"].encode())):
        raise ValueError("candidate mismatch")
    for field, expected in binding.items():
        if field.endswith("_digest") and by_step["run.start"]["inputs"].get(field) != expected:
            raise ValueError(f"run binding mismatch: {field}")

    def counted_fixture(row, seeded):
        step = f'fixture.{row["id"]:02d}.{"seeded" if seeded else "clean"}'
        record = by_step.get(step)
        if record is None:
            return False
        event = read_evidence(record)
        outcome = event["outcome"]
        executable = "plan_lint" if row["check"] == "plan_lint" else "xtask"
        invocation = record["exec"]
        return (
            record["verdict"] == "PASS" and event["checker"] == row["check"]
            and event["trial"] == row["id"] and event["profile"] == row.get("profile")
            and invocation["bin"] == executable and invocation["exit"] == outcome["exit"]
            and (row["check"] == executable or invocation["argv"][1] == row["check"])
            and matches_row(row, outcome, outcome["findings"], seeded)
            and (not seeded or record["fault"]["control"] == f'{row["check"]}:{row["diagnostic"]}')
        )

    measures = []
    for row in sorted(rows, key=lambda r: r["id"]):
        clean = counted_fixture(row, False)
        seeded = counted_fixture(row, True)
        first = by_step.get(f'fixture.{row["id"]:02d}.clean')
        second = by_step.get(f'fixture.{row["id"]:02d}.seeded')
        if first is not None and second is not None:
            one, two = first["inputs"], second["inputs"]
            if one["pair_delta"] != two["pair_delta"] or one["materialized_fixture"] == two["materialized_fixture"]:
                seeded = False
        measures.append({"id": row["id"], "checker": row["check"], "seed": row["name"],
                         "control": f'{row["check"]}:{row["diagnostic"]}' if seeded else "missed",
                         "clean": clean, "detected": clean and seeded})

    profile_rows = []
    live_total = live_passed = planned = 0
    for profile in sorted(declared):
        item = by_step.get(f"profiles.{profile}")
        event = read_evidence(item)["outcome"] if item is not None else {"verdict": "NOT-RUN"}
        if event["verdict"] == "ACTIVE":
            for check in LIVE:
                planned += 1
                execution = by_step.get(f"live.{profile}.{check}")
                if execution is not None:
                    live_total += 1
                    live_passed += execution["verdict"] == "PASS"
        profile_rows.append({"profile_id": profile, **event})

    caught = sum(r["detected"] for r in measures)
    clean_count = sum(r["clean"] for r in measures)
    run_status = by_step["run.end"]["verdict"]
    if caught != len(rows) or clean_count != len(rows) or run_status == "FAIL":
        verdict = "FAIL"
    elif run_status != "PASS" or planned == 0 or live_total != planned or live_passed != planned:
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
        "resolved_profiles": [p["profile_id"] for p in profile_rows if p["verdict"] == "ACTIVE"],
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


def self_test():
    rows = load_matrix()
    assert canonical({"revision": "abc", "profiles": []}) == canonical({"profiles": [], "revision": "abc"})
    for row in rows:
        observed = row_oracle(row, True)
        findings = [row.get("match", {})] * row.get("count", 1)
        assert matches_row(row, observed, findings, True), row["name"]
        assert matches_row(row, row_oracle(row, False), [], False), row["name"]
        assert not matches_row(row, {**observed, "diagnostics": ["wrong_control"]}, findings, True)
        assert not matches_row(row, {**observed, "diagnostics": [row["diagnostic"], "stack_lock"]}, findings, True)
        assert not matches_row(row, {**observed, "exit": 1 if row["exit"] == 8 else 8}, findings, True)


def load_matrix():
    matrix = json.loads(text(MATRIX))
    rows = matrix["rows"]
    if matrix["schema"] != "fpline.bd010_matrix/1":
        raise ValueError("unsupported BD-010 matrix")
    if sorted(row["id"] for row in rows) != list(range(1, 29)) or len({r["name"] for r in rows}) != len(rows):
        raise ValueError("BD-010 matrix must uniquely cover the 23 specified and five added rows")
    cli = set(re.findall(r'Command\s*\{\s*name:\s*"(check-[a-z-]+)"', text(ROOT / "xtask/src/main.rs")))
    controls = {row["check"] for row in rows}
    if cli | {"plan_lint"} != controls or set(LIVE) != controls:
        raise ValueError(f"BD-010 matrix/CLI roster drift: {sorted(controls ^ (cli | {'plan_lint'}))}")
    return rows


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
    declared = [p["id"] for p in tomllib.loads(text(PROFILES))["profile"]]
    if not declared or len(declared) != len(set(declared)):
        raise ValueError("expected a unique nonempty BuildProfile roster")
    candidate, candidate_verified = candidate_identity(os.getenv("FPLINE_BD010_BUILD_SOURCE", ""))
    binding = material_binding(rows, candidate, args.xtask.resolve())
    producer = Producer(output, args.xtask.resolve(), binding)
    inputs = {
        "commit": digest(candidate.encode()), "rule": binding["rule_digest"],
        "profiles": binding["profiles_digest"], "fixture_manifest": binding["fixture_manifest_digest"],
        "oracle": binding["oracle_manifest_digest"],
    }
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
    except (OSError, subprocess.TimeoutExpired) as error:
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
    return int(log_summary["verdict"] != "PASS")


if __name__ == "__main__":
    raise SystemExit(main())
