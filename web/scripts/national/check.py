"""Holds the national gas model to the state-to-state flows EIA reports, which the model never uses.

    python3 -B check.py TWIN SOURCES 2024 2023 ...

prints, for each year, the model's error and that of a simple rule: share the same state balances over the state borders in
proportion to reported pipeline capacity. The error is the sum of the misses over the sum of the reported net flows.
"""
import sys
from collections import Counter, defaultdict
from multiprocessing import Pool

import numpy as np

import facts
import gasnet
import model


def between(q, a_state, b_state, a, b, put, count):
    """Net million cubic feet carried between each pair of states: {(s, t): from s to t}, s before t in the alphabet.

    Gas that leaves a state's outline for water or a neighbour country and comes back ashore elsewhere is credited from
    where it left to where it landed, in proportion where there are several.
    """
    out = Counter()

    def add(s, t, v):
        if s != t:
            out[min(s, t), max(s, t)] += v if s < t else -v

    land = (a_state != "") & (b_state != "")
    for i in np.flatnonzero(land & (a_state != b_state)):
        add(str(a_state[i]), str(b_state[i]), q[i])
    outside = (a_state == "") & (b_state == "")
    group = model.merged(count, zip(a[outside], b[outside]))
    came, went = defaultdict(Counter), defaultdict(Counter)
    for i in np.flatnonzero((a_state == "") ^ (b_state == "")):
        state, g, v = (str(a_state[i]), group[b[i]], q[i]) if b_state[i] == "" else (str(b_state[i]), group[a[i]], -q[i])
        (came if v > 0 else went)[g][state] += abs(v)
    own = np.zeros(group.max() + 1)
    np.add.at(own, group, np.maximum(put, 0))
    for g, to in went.items():
        total = sum(came[g].values()) + own[g]
        for s, v in came[g].items():
            for t, w in to.items():
                add(s, t, v * w / total if total else 0)
    return {k: v / model.M3S for k, v in out.items()}


def reported(twin, names):
    code = {n: c for c, n in names.items()}
    flow, room = Counter(), Counter()
    for (x, y), (v, c) in facts.state_flows(twin).items():
        if x in code and y in code and "AK" not in (code[x], code[y]):
            s, t = code[x], code[y]
            flow[min(s, t), max(s, t)] += (v or 0) * (1 if s < t else -1)
            room[min(s, t), max(s, t)] += c or 0
    return dict(flow), dict(room)


def shared(balance, room):
    """The simple rule: state balances carried over a network of states whose borders conduct in proportion to capacity."""
    names = sorted(balance)
    at = {s: i for i, s in enumerate(names)}
    L = np.zeros((len(names),) * 2)
    for (s, t), c in room.items():
        if s in at and t in at:
            i, j = at[s], at[t]
            L[i, i] += c
            L[j, j] += c
            L[i, j] -= c
            L[j, i] -= c
    v = np.array([balance[s] for s in names])
    p = np.linalg.lstsq(L, v - v.mean(), rcond=None)[0]
    return {(s, t): c * (p[at[s]] - p[at[t]]) for (s, t), c in room.items() if s in at and t in at}


def error(guess, truth):
    return sum(abs(guess.get(k, 0) - truth.get(k, 0)) for k in {*guess, *truth}) / sum(abs(v) for v in truth.values())


def year(job):
    twin, sources, y = job
    facts.YEAR = y
    n = gasnet.build(twin, sources)
    got = between(n.q, n.a_state, n.b_state, n.a, n.b, n.put, n.count)
    truth, room = reported(twin, n.states.names)
    balance = {str(s): n.put[n.group_state == s].sum() / model.M3S for s in np.unique(n.group_state) if s}
    rule = shared(balance, room)
    return y, error(got, truth), error(rule, truth), got, truth, rule


if __name__ == "__main__":
    twin, sources, *years = sys.argv[1:]
    with Pool(min(4, len(years))) as pool:
        for y, mine, simple, got, truth, rule in pool.imap(year, [(twin, sources, int(y)) for y in years]):
            print(f"{y}: model {mine:.1%}, capacity share {simple:.1%}, over {len(truth)} borders and {sum(map(abs, truth.values())) / 1e6:.1f} trillion cubic feet", flush=True)
            if len(years) == 1:
                for k in sorted(truth, key=lambda k: -abs(truth[k]))[:40]:
                    print("  ", *k, "reported", round(truth[k] / 1e3), "model", round(got.get(k, 0) / 1e3), "share", round(rule.get(k, 0) / 1e3))
