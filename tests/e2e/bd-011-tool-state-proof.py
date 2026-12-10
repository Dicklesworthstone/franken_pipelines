#!/usr/bin/env python3
"""Print a Cargo --config argument for a Git-free, exact RCH source archive.

Run on the dispatcher against the same commit passed to rch exec --base with
--clean-overlay --no-overlay. The compiled scanner checks RCH's source stamp.
"""

import argparse
import json
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("commit")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    candidate = subprocess.check_output(
        ["git", "rev-parse", "--verify", "--end-of-options", args.commit + "^{commit}"],
        cwd=root, text=True,
    ).strip()
    tree = subprocess.check_output(
        ["git", "rev-parse", "--verify", candidate + "^{tree}"], cwd=root, text=True,
    ).strip()
    directories = [".rch-tmp", "target", ".rch-clean-overlay-base.tar"]
    tracked = subprocess.check_output(
        ["git", "--literal-pathspecs", "ls-tree", "-rz", tree, "--", *directories],
        cwd=root,
    )
    if tracked:
        parser.exit(1, "secret_scan_tracked_tool_state: candidate tracks paths in .rch-tmp, target, or .rch-clean-overlay-base.tar\n")
    proof = json.dumps(
        {"schema": "fpline.secret_scan_tool_state/1", "candidate": candidate, "tree": tree,
         "untracked": directories}, separators=(",", ":"),
    )
    print(f"env.FPLINE_TOOL_STATE_TREE_PROOF.value='{proof}'")


if __name__ == "__main__":
    main()
