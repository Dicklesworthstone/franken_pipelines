"""Run every P3c round-5 verification script with python3 -I and record its output next to it as <name>.out.

Run: python3 -I run_all.py
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = [
    "p11_blowdown_zb.py",
    "p12_spill_ledger.py",
    "p13_detection_power.py",
    "p14_lds_parity.py",
    "p15_cluster_unity.py",
    "p16_union_p17_first_passage.py",
    "p18_policy_dependence_x06_is.py",
]
for name in SCRIPTS:
    path = os.path.join(HERE, name)
    res = subprocess.run([sys.executable, "-I", path], capture_output=True, text=True, cwd=HERE)
    out = os.path.join(HERE, name[:-3] + ".out")
    with open(out, "w", encoding="utf-8") as fh:
        fh.write(res.stdout)
        if res.stderr:
            fh.write("\n[stderr]\n" + res.stderr)
    print(f"{name}: exit {res.returncode}, {len(res.stdout.splitlines())} lines -> {os.path.basename(out)}")
