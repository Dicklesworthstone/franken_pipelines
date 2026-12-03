#!/usr/bin/env python3
"""Require actual Clippy refusals at every forbidden deterministic-math call."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def main() -> int:
    root = Path(__file__).resolve().parents[1]
    fixture = root / "crates/fpline-core/fixtures/clippy_boundary.rs"
    expected_lines = [
        number
        for number, line in enumerate(fixture.read_text().splitlines(), 1)
        if line.endswith("// forbidden")
    ]
    if len(expected_lines) != 15:
        raise RuntimeError("the boundary fixture must exercise all 15 forbidden methods")

    with tempfile.TemporaryDirectory(prefix="fpline-clippy-") as temporary:
        manifest = Path(temporary) / "Cargo.toml"
        manifest.write_text(
            '[package]\nname = "fpline-core-clippy-negative"\n'
            'version = "0.0.0"\nedition = "2024"\npublish = false\n'
            "[workspace]\n[lib]\npath = " + json.dumps(str(fixture)) + "\n"
            "[dependencies]\n"
            'libm = { version = "=0.2.15", default-features = false, '
            'features = ["force-soft-floats"] }\n'
        )
        environment = os.environ.copy()
        environment["CLIPPY_CONF_DIR"] = str(root)
        result = subprocess.run(
            [
                environment.get("CARGO", "cargo"),
                "clippy",
                "--offline",
                "--manifest-path",
                str(manifest),
                "--message-format=json",
                "--",
                "-Dwarnings",
                "-Dclippy::disallowed_methods",
            ],
            cwd=root,
            env=environment,
            text=True,
            capture_output=True,
            check=False,
        )

    observed_lines = []
    unexpected = []
    for line in result.stdout.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if message.get("reason") != "compiler-message":
            continue
        diagnostic = message["message"]
        code = (diagnostic.get("code") or {}).get("code")
        if code == "clippy::disallowed_methods":
            primary = [
                span for span in diagnostic["spans"]
                if span["is_primary"] and Path(span["file_name"]) == fixture
            ]
            observed_lines.extend(span["line_start"] for span in primary)
        elif diagnostic["level"] in ("warning", "error"):
            unexpected.append(diagnostic["message"])

    if result.returncode == 0 or sorted(observed_lines) != expected_lines or unexpected:
        sys.stderr.write(result.stdout)
        sys.stderr.write(result.stderr)
        sys.stderr.write(
            "Clippy boundary probe failed: expected forbidden lines "
            f"{expected_lines}, observed {sorted(observed_lines)}, "
            f"unexpected diagnostics {unexpected}\n"
        )
        return 1

    print("PASS: Clippy rejected all 15 direct math calls at their expected source lines")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
