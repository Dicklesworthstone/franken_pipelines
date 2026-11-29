"""R5 P7: recount the §52.3 register (§52.6), §52.4 INT rows, §52.5 conflicts, §53.1 risks and the §54 OPEN tables.

Stdlib only: nothing here is estimated, everything is counted. Run from the workspace root:

    python3 -I planning/review/R5-sims/P7/register_counts.py planning/draft/P7_verification_gates_risks_opens.md

Method (the §52.6 method): parse every row of the §52.3 table (escaped pipes honoured); split the ID cell on commas
and brackets; expand "-11"-style sibling shorthand against the previous full id; kind = the text before " · " in the
Certifies cell (a composite row, written "K ∧ F" or "K → R", is counted as composite); first milestone = the first Mn
in the Milestone cell, else "assembly, cadence or trigger only"; a kill fallback is a ✖ in the Fallback cell.
"""
import collections
import re
import sys

SPLIT = re.compile(r"(?<!\\)\|")


def cells(line):
    return [c.strip() for c in SPLIT.split(line)[1:-1]]


def section(lines, start_prefix, end_prefix):
    s = next(i for i, l in enumerate(lines) if l.startswith(start_prefix))
    e = next(i for i, l in enumerate(lines) if i > s and l.startswith(end_prefix))
    return lines[s:e]


def expand_ids(cell):
    toks = [t.strip() for t in re.split(r"[,\[\]]", cell) if t.strip()]
    out, last = [], None
    for t in toks:
        t = t.split(" ")[0]
        if t.startswith("-") and last:
            out.append(re.sub(r"-\d+$", t, last))
        elif re.match(r"^(GATE|KA|KILL)-", t):
            out.append(t)
            last = t
    return out


def main():
    lines = open(sys.argv[1], encoding="utf-8").read().split("\n")
    reg = section(lines, "### 52.3", "### 52.4")
    rows = [cells(l) for l in reg if l.startswith("| ") and not l.startswith("| ID ") and not l.startswith("|---")]
    bad = [r[0] for r in rows if len(r) != 7]
    rows = [r for r in rows if len(r) == 7]
    ids = []
    for r in rows:
        ids += expand_ids(r[0])
    dup = [k for k, v in collections.Counter(ids).items() if v > 1]
    pref = collections.Counter(i.split("-")[0] for i in set(ids))
    kinds = collections.Counter()
    for r in rows:
        k = r[2].split(" · ")[0].strip()
        kinds["composite" if len(k) > 1 else k] += 1
    first = collections.Counter()
    for r in rows:
        m = re.search(r"(?<![Pp]ost-)\bM([0-6])\b", r[5])
        if m:
            first["M" + m.group(1)] += 1
        elif re.search(r"[Pp]ost-M6", r[5]):
            first["post-M6 frontier"] += 1
        else:
            first["assembly/cadence/trigger"] += 1
    kills = sum(1 for r in rows if "✖" in r[6])
    print(f"§52.3 records: {len(rows)}; malformed rows: {bad or 'none'}; distinct ids: {len(set(ids))}; "
          f"duplicate ids: {dup or 'none'}")
    print("by prefix: " + ", ".join(f"{k} {v}" for k, v in sorted(pref.items())))
    print(f"kill fallbacks (✖): {kills}")
    print("by kind: " + ", ".join(f"{k} {v}" for k, v in kinds.most_common()))
    print("by first milestone: " + ", ".join(f"{k} {first[k]}" for k in
                                             ["M0", "M1", "M2", "M3", "M4", "M5", "M6", "post-M6 frontier", "assembly/cadence/trigger"]))
    comp = [(r[0], r[2].split(" · ")[0]) for r in rows if len(r[2].split(" · ")[0].strip()) > 1]
    print(f"composite rows: {comp}")
    ints = [cells(l) for l in section(lines, "### 52.4", "### 52.5") if l.startswith("| INT-")]
    print(f"§52.4 INT rows: {len(ints)}")
    conf = [cells(l) for l in section(lines, "### 52.5", "### 52.6") if re.match(r"^\| C-\d+ ", l)]
    status = collections.Counter("Part VII" if c[-1].startswith("Part VII") else "resolved" for c in conf)
    print(f"§52.5 conflicts: {len(conf)}; " + ", ".join(f"{k} {v}" for k, v in status.items()))
    for sec, end in (("### 54.2", "### 54.3"), ("### 54.3", "### 54.4"), ("### 54.4", "### 54.5")):
        rs = [cells(l) for l in section(lines, sec, end) if re.match(r"^\| (\*\*)?OPEN-", l)]
        print(f"§{sec[4:]} OPEN rows: {len(rs)}")
        if sec == "### 54.4":
            st = collections.Counter(re.split(r"[ ;,(.]", r[-1].strip())[0].lower() for r in rs)
            print("   §54.4 first word of Status: " + ", ".join(f"{k} {v}" for k, v in st.most_common()))
    risks = [cells(l) for l in section(lines, "### 53.1", "### 53.2") if re.match(r"^\| RISK-\d+ ", l)]
    print(f"§53.1 risks: {len(risks)} (last {risks[-1][0] if risks else None})")
    nums = sorted(set(int(m) for m in re.findall(r"OPEN-(\d{3})\b", "\n".join(lines))))
    print(f"numeric OPEN ids used: highest {nums[-1]}; count {len(nums)}")


if __name__ == "__main__":
    main()
