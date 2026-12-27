"""What each gas company sent over each state line in a year, by its own filings with EIA (Form 176, part 6), and which line of its
carried it.

A company files the gas it sends out of a state, and to whom in which other state. Whoever takes it files the same gas from the other
side. EIA's totals from state to state are the sums of these. PUDL (Catalyst Cooperative) publishes the filings as tables, and

    python3 -B web/scripts/national/filings.py SOURCES

makes plain text of the two used here. Only that needs pyarrow. web/README.md says where the tables are from.

Nothing here sizes a pipe or places gas. `fit.py` fits the flows to the filings and is scored on those it was not shown.
"""
import csv
import os
import re
import sys
from collections import Counter, defaultdict

import numpy as np

from names import key

# A company's name on the form → its key on the map, where the words alone don't settle it.
CALLED = {
    "BBT MIDLA": "MIDLA NATCHEZ",
    "BBT OZARK": "OZARK",
    "BHE GT S": "EASTERN STORAGE",  # BHE GT&S: Eastern Gas Transmission and Storage, which was Dominion Transmission
    "COVE POINT LNG": "DOMINION COVE POINT LNG",
    "ENABLE MS RIVER": "ENABLE MISSISSIPPI RIVER",
    "MISSIPPI RIVER": "ENABLE MISSISSIPPI RIVER",
    "TRANSCANADA NW": "GAS TRANSMISSION NORTHWEST",
}
LOWER = set("AL AR AZ CA CO CT DC DE FL GA IA ID IL IN KS KY LA MA MD ME MI MN MO MS MT NC ND NE NH NJ NM NV NY OH OK OR PA RI SC SD TN TX UT VA VT WA WI WV WY".split())
# PUDL spells the legal forms out, and the form cuts long names off in the middle of them.
LEGAL = re.compile(r"\blimited (liab\w*( \w+)?|partnership|part\w*)\s*$", re.I)


TABLES = ("gas_exports", "gas_imports")


def plain(folder):
    """Writes each table as tab-separated text, row by row as PUDL has it."""
    import pyarrow.parquet

    os.makedirs(f"{folder}/tsv", exist_ok=True)
    for name in TABLES:
        rows = pyarrow.parquet.read_table(f"{folder}/core_eia176__yearly_{name}.parquet").to_pylist()
        with open(f"{folder}/tsv/{name}.tsv", "w", newline="") as f:
            w = csv.DictWriter(f, rows[0], delimiter="\t", lineterminator="\n")
            w.writeheader()
            w.writerows(rows)


def who(name):
    k = key(LEGAL.sub("", name or ""))
    return CALLED.get(k, k)


def table(sources, name, year):
    with open(os.path.join(sources, "eia-176", "tsv", f"{name}.tsv"), newline="") as f:
        return [r for r in csv.DictReader(f, delimiter="\t") if int(r["report_year"]) == year]


def volume(row):
    return float(row["volume_mcf"] or 0)


def transfers(sent, got):
    """Every filing of gas sent by pipeline from one of the lower 48 states to another: [(sender, receiver, from, to, million cubic feet)].
    All of it counts but what went by truck. From 2015 on just two filings between states say anything else: one leaves it blank, and in
    2022 Alliance Pipeline has 504 billion cubic feet going from Iowa to Illinois by vessel, which EIA's totals count.

    The form has numbers for the companies that file and names only for those they deal with. So a sender is called what the
    companies that took its gas call it: the same gas, from one state to the other, in both their filings."""
    taken, called = defaultdict(list), defaultdict(Counter)
    for r in got:
        taken[r["supplier_location"], r["operating_state"], volume(r)].append(r)
    for r in sent:
        for t in taken[r["operating_state"], r["recipient_location"], volume(r)] if volume(r) else ():
            called[r["operator_id_eia"]][who(t["supplier_name"])] += volume(r)
    out = []
    for r in sent:
        gas, s, t = volume(r), r["operating_state"], r["recipient_location"]
        if gas and s != t and {s, t} <= LOWER and r["mode_of_transportation"] != "truck":
            names = called.get(r["operator_id_eia"])
            out.append((names.most_common(1)[0][0] if names else "", who(r["recipient_name"]), s, t, gas / 1000))
    return out


def read(sources, year):
    return transfers(table(sources, "gas_exports", year), table(sources, "gas_imports", year))


def over(first, last, first_state, last_state, place_state, links):
    """The state lines each link passes over, from its first end to its last: [(link, from, to)]. A place can span one too: what comes to it
    in one state and leaves in another has crossed. Water and other countries are the state "". """
    out = []
    for i in links:
        way = [place_state[first[i]], first_state[i], last_state[i], place_state[last[i]]]
        out += [(int(i), str(s), str(t)) for s, t in zip(way, way[1:]) if s != t]
    return out


def passed(net):
    """The companies whose lines pass over each state line of a network that `gasnet.build` made: {(company, state, state)}."""
    return {(net.operator[i], s, t) for i, s, t in over(net.a, net.b, net.a_state, net.b_state, net.group_state, np.flatnonzero(net.a != net.b))}


def carried(filed, lines):
    """Puts filed gas on the lines that carried it. `lines` lists (company, state, state) for the borders each company's lines pass over.

    A company often files gas straight from one state to another far off: Texas Gas from Ohio to Louisiana. It went along the company's own
    line, through each state between, so it counts at every border on the way, against what goes the other way there. A line under the
    sea joins the states it lands in when nothing on land does.

    Returns ({(company, s, t): million cubic feet from s to t}, s before t in the alphabet; for each of those, the filings that it comes
    from, as pairs of states; and [(company, from, to, gas)] for what no line on the map could have carried)."""
    beside = defaultdict(lambda: defaultdict(set))
    for o, s, t in lines:
        beside[o][s].add(t)
        beside[o][t].add(s)
    gas, by, left = Counter(), defaultdict(set), []
    for sender, receiver, s, t, v in filed:
        for o in (sender, receiver):
            if way := path(beside[o], s, t) or path(beside[o], s, t, sea=True):
                break
        else:
            left.append((sender, s, t, v))
            continue
        for x, y in zip(way, way[1:]):
            at = (o, min(x, y), max(x, y))
            gas[at] += v if x < y else -v
            by[at] |= {(min(s, t), max(s, t)), at[1:]}
    return dict(gas), dict(by), left


def path(beside, s, t, sea=False):
    """The fewest states that lead from s to t along a company's lines, or None."""
    came, queue = {s: None}, [s]
    for x in queue:
        for y in sorted(beside.get(x, ())):
            if y not in came and (y or sea):
                came[y] = x
                queue.append(y)
    if t not in came:
        return None
    way = [t]
    while came[way[-1]] is not None:
        way.append(came[way[-1]])
    return way[::-1]


if __name__ == "__main__":
    plain(os.path.join(sys.argv[1], "eia-176"))
