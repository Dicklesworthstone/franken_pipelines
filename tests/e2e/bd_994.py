"""BD-994. Check worked examples, then consume the real BD-009 stage log."""
from fractions import Fraction
from pathlib import Path
import hashlib
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
import time
import tomllib

import testlog_v1 as tl

ROOT = Path(__file__).resolve().parents[2]
LINT = ROOT / "planning/tools/plan_lint.py"
E2E = ROOT / "tests/e2e"
RSS = ROOT / "crates/fpline-harvest/tests/fixtures/ecollection/rss-2026-12-02-first-item.xml"
CASES = {
    "books": (311, "WORD-BANNED", "  $12 DCF, 2.4× coverage and 2× leverage. Each step preserves its named"),
    "authz": (148, "KEY-GRAMMAR", "fpline effect withdraw eff_ID --expect-digest DIGEST --key fpline1:WORLD:withdraw:SCOPE:eff_ID:NT:g0"),
    "cli": (50, "KEY-GRAMMAR", '  --key "fpline1:$WORLD:raw:ecollection:$sha.$OBSERVED:NT:g0"'),
    "service": (1167, "VERB-NONCANON", 'Run `fpline survey coverage show main --company-id C001060 --year 2025 --as-of "$CUT"`'),
    "prover": (74, "CRATE-NONCANON", "`fpline-fuel-manifest review snapshot.json plan.json tolerances.toml public-cas`."),
}
EXPANSIONS = {
    "key_world": ("cli", "key=$(printf ", "WORLD"),
    "key_hash": ("cli", "key=$(printf ", "sha"),
    "key_time": ("cli", "key=$(printf ", "OBSERVED"),
    "ingest_hash": ("cli", "  --staged-rss-sha256 ", "sha"),
    "ingest_time": ("cli", "  --staged-rss-sha256 ", "OBSERVED"),
    "ingest_key": ("cli", "  --key ", "key"),
    "survey_cut": ("service", "fpline survey coverage show ", "CUT"),
}


def one_line(doc, prefix):
    (match,) = [s for s in doc.splitlines() if s.startswith(prefix)]
    return match


def books(doc):
    version = tomllib.loads(Path("registries/metrics/metrics_v1.toml").read_text())
    match = re.search(r"a (\d+)× ratio of debt to trailing twelve-month\s+adjusted EBITDA \(\$(\d+) / \$(\d+) under `([a-z-]+)`\)", doc)
    if not match:
        return False
    ratio, debt, basis, definition = match.groups()
    return (version["version"] == "metrics@1" and definition == version["Leverage"] == "debt-over-ltm-adjusted"
            and (int(debt), int(basis)) == (60, 30) and Fraction(int(debt), int(basis)) == int(ratio) == 2)


def authz(doc):
    line = one_line(doc, "fpline effect withdraw eff_" + "1" * 64)
    argv = shlex.split(line)
    rows = tomllib.loads(Path("crates/fpline-cli/catalog/verbs.toml").read_text())["verbs"]
    (row,) = [r for r in rows if r["id"] == "effect.withdraw"]
    return (argv in [x["argv"] for x in row["examples"]]
            and argv[-1].split(":") == ["fpline1", "sim.w7kq2ma.3e81c0d9", "withdraw", "SYS-A", argv[3], "NT", "g0"])


def expanded_words(line, bindings):
    # Only the simple shell words used here. shlex.split alone turns '$CUT'
    # and "$CUT" into the same token. Never execute a command from Markdown.
    words = []
    for word in re.split(r"[ \t]+", line):
        variable = re.fullmatch(r'"\$([A-Za-z_][A-Za-z_0-9]*)"', word)
        if variable and variable[1] in bindings:
            words.append(bindings[variable[1]])
        elif re.fullmatch(r"""(['"]?)[a-zA-Z0-9_%:./-]+\1""", word):
            words.append(word.strip("'\""))
        else:
            return None
    return words


def cli(doc):
    key_line = one_line(doc, "key=$(printf ")
    if not key_line.endswith(")"):
        return False
    recipe = key_line.removeprefix("key=$(").removesuffix(")")
    command = one_line(doc.replace("\\\n", ""), "fpline --json filing ingest --record-kind ecollection_rss")
    fixture = hashlib.sha256(RSS.read_bytes()).hexdigest()
    for world in ("sho.deplocal.1", "sho.local.2"):
        for sha in (fixture, hashlib.sha256(b"second input").hexdigest()):
            for stamp in ("1796256000", "1796256001"):
                bindings = {"WORLD": world, "sha": sha, "OBSERVED": stamp}
                argv = expanded_words(recipe, bindings)
                if argv != ["printf", "%s:%s:raw:ecollection:%s.%s:NT:g0", "fpline1", world, sha, stamp]:
                    return False
                actual = subprocess.check_output(["bash", "-c", 'printf "$@"', "bd994", *argv[1:]], text=True)
                if actual.split(":") != ["fpline1", world, "raw", "ecollection", sha + "." + stamp, "NT", "g0"]:
                    return False
                bindings["key"] = actual
                if expanded_words(command, bindings) != [
                    "fpline", "--json", "filing", "ingest", "--record-kind", "ecollection_rss",
                    "--staged-rss-sha256", sha, "--retrieved-at-unix-secs", stamp, "--key", actual,
                ]:
                    return False
    return f"fpline1:sho.deplocal.1:raw:ecollection:{fixture}.1796256000:NT:g0" in doc


def service(doc):
    command = one_line(doc, "fpline survey coverage show ")
    prefix = "fpline survey coverage show main --company-id C001060 --year 2025 --as-of".split()
    return ("fpline survey coverage show <system>" in doc and "operator access" in doc
            and all(expanded_words(command, {"CUT": cut}) == [*prefix, cut]
                    for cut in ("anc_0000000000000001", "anc_0000000000000002")))


def prover(doc):
    argv = shlex.split(one_line(doc, "fplined fuel-manifest review "))
    base = Path("crates/fpline-service")
    package = tomllib.loads((base / "Cargo.toml").read_text())
    if (argv != "fplined fuel-manifest review snapshot.json plan.json tolerances.toml public-cas".split()
            or package["package"]["name"] != "fpline-service"
            or package["package"].get("autobins", True)
            or not {"m0", "m1"} <= package["features"].keys()
            or {t["name"] for t in package["bin"]} != {"fplined", "fpline-scored"}):
        return False
    # The review code is now a feature-gated offline subcommand. Verify the
    # target, module and forwarding path in addition to the worked argv.
    target = next(t for t in package["bin"] if t["name"] == argv[0])
    if target["path"] != "src/main.rs":
        return False
    main = (base / target["path"]).read_text()
    module = (base / "src/bin/fpline-fuel-manifest.rs").read_text()
    return ('#[cfg(all(feature = "m0", feature = "m1"))]\n'
            '#[path = "bin/fpline-fuel-manifest.rs"]\nmod fuel_manifest;' in main
            and f'args.first().is_some_and(|s| s == "{argv[1]}")' in main
            and 'return fuel_manifest::run(&args[1..]);' in main
            and 'fpline_service::fuel_manifest::run(args)' in module)


def main():
    from importlib import import_module
    sys.path.insert(0, str(LINT.parent))
    lint = import_module("plan_lint")
    log = Path(os.environ["FPLINE_TESTLOG_OUT"]).resolve()
    log.parent.mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="bd994-", dir=log.parent))
    xtask = os.environ["XTASK_BIN"]
    inputs = {f"bin:{name}": tl.blake3_file(str(path)) for name, path in (
        ("xtask", xtask), ("plan_lint", LINT), ("plan_render", LINT.with_name("plan_render.py")))}
    cases_digest = tl.blake3_bytes(tl.canonical_json([CASES, EXPANSIONS]).encode())
    inputs.update(stack_lock=tl.blake3_file("franken-stack.lock"),
                  registry=tl.blake3_file("planning/draft/REGISTRIES.md"),
                  fixtures=cases_digest, mutation_library=cases_digest, driver=tl.blake3_file(__file__),
                  metrics=tl.blake3_file("registries/metrics/metrics_v1.toml"),
                  catalog=tl.blake3_file("crates/fpline-cli/catalog/verbs.toml"),
                  manifest=tl.blake3_file("crates/fpline-service/Cargo.toml"),
                  daemon=tl.blake3_file("crates/fpline-service/src/main.rs"),
                  adapter=tl.blake3_file("crates/fpline-service/src/bin/fpline-fuel-manifest.rs"),
                  crosswalk=tl.blake3_file("data/golden/bd-006/crosswalk-42.1.toml"),
                  excerpt=tl.blake3_file(str(RSS)), bd009=tl.blake3_file(str(E2E / "bd-009-plan-lint.py")))
    label, inputs["commit"] = tl.commit_digest(str(ROOT), list(inputs.values()))
    writer = tl.TestlogWriter("BD-994", str(ROOT), str(E2E / "bd-994.sh"), "bootstrap-xtask", inputs, label)

    def record(step, ok, elapsed, detail, *, pins=None, execution=None, trial=None, control="plan_lint"):
        fault = None
        if trial is not None:
            fault = dict(library=cases_digest, trial=trial, **{"class": "contract.drift"},
                         control=control if ok else "missed")
        if not ok:
            print(f"{step}: {detail}", file=sys.stderr)
        writer.emit(step=step, inputs=pins or {}, gate="GATE-PLAN-LINT-01", stage="M0",
                    expected={"t": "bool", "v": True, "src": "spec:BD-994/" + step},
                    observed=tl.capture_typed_value({"ok": ok, **detail}), cmp_op="eq",
                    verdict="PASS" if ok else "FAIL", reason=None if ok else step + " failed",
                    decision=("caught" if ok else "missed") if fault else "measured",
                    refusal=None, fault=fault, exec_rec=execution, elapsed_ms=elapsed)

    for check in (books, authz, cli, service, prover):
        start = time.monotonic()
        name = check.__name__
        path = Path(f"crates/fpline-{name}/CONTRACT.md")
        detail = {"source": str(path)}
        try:
            ok = check(path.read_text())
        except (ValueError, IndexError, KeyError, OSError, subprocess.CalledProcessError) as exc:
            ok, detail["error"] = False, str(exc)
        record("example." + name, ok, (time.monotonic() - start) * 1000, detail,
               pins={"contract": tl.blake3_file(str(path))})

    # Unique filenames preserve source identity even when two cases share a rule.
    for name, (line, _, text) in CASES.items():
        # Both original commands were fenced. Preserve their context so a
        # key failure cannot get a second, unrelated bare-verb diagnostic.
        if name in ("authz", "cli"):
            snippet = "\n" * (line - 2) + "```sh\n" + text + "\n```\n"
        else:
            snippet = "\n" * (line - 1) + text + "\n"
        (scratch / (name + ".md")).write_text(snippet)
    for trial, name in enumerate([*CASES, "combined"]):
        start = time.monotonic()
        names = list(CASES) if name == "combined" else [name]
        files = [str(scratch / (item + ".md")) for item in names]
        status, findings, _ = lint.run_lint(files)
        actual = sorted(f"{x['file']}:{x['line']}:{x['check']}" for x in findings if x["severity"] == "error")
        expected = sorted(f"{item}.md:{CASES[item][0]}:{CASES[item][1]}" for item in names)
        record("mutation." + name, status == 1 and actual == expected, (time.monotonic() - start) * 1000,
               {"exit": status, "expected": expected, "found": actual}, trial=trial,
               pins={"mutation_library": cases_digest, "bin:plan_lint": inputs["bin:plan_lint"]})

    for trial, (site, (name, prefix, variable)) in enumerate(EXPANSIONS.items(), len(CASES) + 1):
        start = time.monotonic()
        path = Path(f"crates/fpline-{name}/CONTRACT.md")
        doc = path.read_text()
        check = cli if name == "cli" else service
        token = f'"${variable}"'
        replacements = {"single": f"'${variable}'", "escaped": f'"\\${variable}"', "bare": f"${variable}"}
        rejected = []
        try:
            line = one_line(doc, prefix)
            if line.count(token) == 1 and check(doc):
                for kind, replacement in replacements.items():
                    changed = doc.replace(line, line.replace(token, replacement), 1)
                    if changed != doc and not check(changed):
                        rejected.append(kind)
        except (ValueError, IndexError, KeyError, OSError, subprocess.CalledProcessError):
            # A malformed baseline or a broken probe is a failed control.
            rejected = []
        record("mutation.expansion." + site, rejected == list(replacements),
               (time.monotonic() - start) * 1000, {"source": str(path), "rejected": rejected},
               trial=trial, control="expanded_words",
               pins={"contract": tl.blake3_file(str(path)), "mutation_library": cases_digest})

    args = ["check-names", "--root", ".", "--budgets", "registries/budgets.toml",
            "--crosswalk", "data/golden/bd-006/crosswalk-42.1.toml", "--json"]
    proc, execution, elapsed = tl.run_binary("xtask", xtask, inputs["bin:xtask"], args, str(ROOT))
    if proc.stderr:
        print(proc.stderr, file=sys.stderr)
    try:
        result = json.loads(proc.stdout)
    except ValueError:
        result = {}
    ok = (proc.returncode == 0 and isinstance(result, dict) and result.get("verdict") == "PASS"
          and result.get("total_rows") == 75 and result.get("synonyms") == 21)
    record("names", ok, elapsed, {"exit": proc.returncode}, execution=execution,
           pins={"bin:xtask": inputs["bin:xtask"], "budgets": tl.blake3_file(args[4])})

    # Retain all three real aggregate stages even when the scope stage fails.
    # Use the existing BD-009 harness once, including its full mutation suite.
    nested = scratch / "bd009.ndjson"
    start = time.monotonic()
    env = dict(os.environ, FPLINE_TESTLOG_OUT=str(nested))
    child = subprocess.run(["bash", "tests/e2e/bd-009-plan-lint.sh"], env=env, check=False)
    duration = (time.monotonic() - start) * 1000
    raw = nested.read_bytes()
    pins = {name: inputs["bin:" + name] for name in ("plan_lint", "plan_render")}
    digest, trace = tl.validate_log_bytes(raw, expected_bead="BD-009", expected_bin_digests=pins, log_path=nested)
    steps = [json.loads(line) for line in raw.splitlines()]
    for name, source in (("scope", "lint.scope_classification_clean"), ("primary", "lint.live_docs_clean"),
                         ("draft", "lint.live_draft_parts_and_spine_clean")):
        (leg,) = [r for r in steps if r["step"] == source]
        execution = leg["exec"]
        ok = leg["verdict"] == "PASS" and execution["exit"] == 0
        record(name, ok, leg["elapsed_ms"], {"exit": execution["exit"], "source": source},
               pins={"bd009_log": digest, **leg["inputs"]}, execution=execution)
    start = time.monotonic()
    report = subprocess.run([sys.executable, str(LINT), "--self-test", "--json"], stdout=subprocess.PIPE, check=False)
    summary = json.loads(report.stdout)
    ok = (report.returncode == 0 and summary["verdict"] == "PASS"
          and summary["cases_failed"] == 0 and summary["cases_passed"] >= 51)
    record("self_test", ok, (time.monotonic() - start) * 1000,
           {"exit": report.returncode, "passed": summary["cases_passed"], "failed": summary["cases_failed"],
            "errors": [s.partition(":")[0] for s in summary["failures"]]},
           pins={"bin:plan_lint": inputs["bin:plan_lint"], "report": tl.blake3_bytes(report.stdout)})
    ok = child.returncode == 0 and len(steps) >= 51 and all(r["verdict"] == "PASS" for r in steps)
    record("bd009", ok, duration, {"exit": child.returncode, "steps": len(steps) - 2},
           pins={"bd009_log": digest, "bd009_trace": trace})
    result = writer.finish_and_write(str(log))
    print(json.dumps(result))
    return 0 if result["verdict"] == "PASS" else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, ValueError, OSError, KeyError) as error:
        print(f"BD-994 invalid or missing evidence: {error}", file=sys.stderr)
        sys.exit(8)
