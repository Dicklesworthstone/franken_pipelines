"""Holds the national gas model to the state-to-state flows EIA reports, which the model has not seen before `fit.py`.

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


def inside(q, a_state, b_state, a, b, put, state):
    """Gas that changes state within a place: [(flow, from, to, place)].

    A place is one or more line ends tied together, and those can lie in different states: Northern Border's drawing breaks
    off just south of the North Dakota line and goes on just north of it. What comes to a place in one state and leaves it
    in another has crossed, though no link shows it."""
    net = defaultdict(Counter)
    for s, t, m, n, v in zip(a_state, b_state, a, b, q):
        net[m][str(s)] -= v
        net[n][str(t)] += v
    for n in np.flatnonzero(put):
        net[n][str(state[n])] += put[n]
    out = []
    for n, by in net.items():
        came = {s: v for s, v in by.items() if v > 0}
        for s, v in came.items():
            out += [(-w * v / sum(came.values()), s, t, n) for t, w in by.items() if w < 0]
    return out


def between(q, a_state, b_state, a, b, put, state):
    """Net million cubic feet carried between each pair of states: {(s, t): from s to t}, s before t in the alphabet.
    `state` is the state each place's own gas is put in at.

    Gas that leaves a state's outline for water or a neighbour country and comes back ashore elsewhere is credited from
    where it left to where it landed, in proportion where there are several.
    """
    count, hidden = len(state), inside(q, a_state, b_state, a, b, put, state)
    if hidden:
        v, s, t, n = map(np.array, zip(*hidden))
        q, a_state, b_state, a, b = np.append(q, v), np.append(a_state, s), np.append(b_state, t), np.append(a, n), np.append(b, n)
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
        shore, g, v = (str(a_state[i]), group[b[i]], q[i]) if b_state[i] == "" else (str(b_state[i]), group[a[i]], -q[i])
        (came if v > 0 else went)[g][shore] += abs(v)
    own = np.zeros(group.max() + 1)
    np.add.at(own, group, np.where(np.asarray(state) == "", np.maximum(put, 0), 0))
    for g, to in went.items():
        total = sum(came[g].values()) + own[g]
        for s, v in came[g].items():
            for t, w in to.items():
                add(s, t, v * w / total if total else 0)
    return {k: v / model.M3S for k, v in out.items()}


# The least gas that a border report is taken to have left out, as a part of all that the country uses in the year.
LOST = 0.01


def unreported(accounts, borders):
    """What EIA's report of gas crossing the state borders leaves out, by its own accounts: {(s, t): million cubic feet from s to t}.

    What a state makes, draws from storage and gets from other states and from abroad should come to what it uses. Where that leaves one state
    with gas to spare and its neighbour short of it, what they are both out by crossed between them. The largest is taken first, and only
    from a hundredth of the country's use up, since small sums are left over everywhere.

    accounts  {state: its account for the year}
    borders   pairs of states, each in alphabetical order"""
    left = {s: sum(a[k] for k in ("production", "from_storage", "from_states", "from_abroad")) - a["consumption"] for s, a in accounts.items()}
    least, out = LOST * sum(a["consumption"] for a in accounts.values()), {}
    borders = [(s, t) for s, t in borders if s in left and t in left]
    while found := [(min(abs(left[s]), abs(left[t])), s, t) for s, t in borders if left[s] * left[t] < 0]:
        gas, s, t = max(found)
        if gas < least:
            break
        out[s, t] = gas if left[s] > 0 else -gas
        left[s] -= out[s, t]
        left[t] += out[s, t]
    return out


def reported(twin, names, accounts):
    """What crossed each border in the year and what could each day, with the gas that the reports leave out, and that gas by itself."""
    code = {n: c for c, n in names.items()}
    flow, room = Counter(), Counter()
    for (x, y), (v, c) in facts.state_flows(twin).items():
        if x in code and y in code and "AK" not in (code[x], code[y]):
            s, t = code[x], code[y]
            flow[min(s, t), max(s, t)] += (v or 0) * (1 if s < t else -1)
            room[min(s, t), max(s, t)] += c or 0
    lost = unreported(accounts, sorted(flow))
    return {k: v + lost.get(k, 0) for k, v in flow.items()}, dict(room), lost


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


def least(got, truth):
    """The smallest error any flow could have that carries as much out of each state as `got` does. Half the sum of what the
    states are out by, since moving a unit of gas from one state to another mends at most one unit in each."""
    out = Counter()
    for flow, way in ((got, 1), (truth, -1)):
        for (s, t), v in flow.items():
            out[s] += way * v
            out[t] -= way * v
    return sum(map(abs, out.values())) / 2 / sum(abs(v) for v in truth.values())


def year(job):
    twin, sources, y = job
    facts.YEAR = y
    n = gasnet.build(twin, sources)
    got = between(n.q, n.a_state, n.b_state, n.a, n.b, n.put, n.group_state)
    truth, room, lost = reported(twin, n.states.names, n.account)
    raw = {k: v - lost.get(k, 0) for k, v in truth.items()}
    balance = {str(s): n.put[n.group_state == s].sum() / model.M3S for s in np.unique(n.group_state) if s}
    rule = shared(balance, room)
    return y, error(got, truth), error(got, raw), error(rule, truth), least(got, truth), got, truth, rule, lost


if __name__ == "__main__":
    twin, sources, *years = sys.argv[1:]
    with Pool(min(4, len(years))) as pool:
        for y, mine, bare, simple, floor, got, truth, rule, lost in pool.imap(year, [(twin, sources, int(y)) for y in years]):
            print(f"{y}: model {mine:.1%}, {bare:.1%} against the reports as they stand, capacity share {simple:.1%}, least possible {floor:.1%}, over {len(truth)} borders and {sum(map(abs, truth.values())) / 1e6:.1f} trillion cubic feet", flush=True)
            print("   left out of the reports, in billion cubic feet:", {f"{s} to {t}": round(v / 1e3) for (s, t), v in lost.items()}, flush=True)
            if len(years) == 1:
                for k in sorted(truth, key=lambda k: -abs(truth[k]))[:40]:
                    print("  ", *k, "reported", round(truth[k] / 1e3), "model", round(got.get(k, 0) / 1e3), "share", round(rule.get(k, 0) / 1e3))
