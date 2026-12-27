"""Fits the national gas flows to what crossed the state borders by EIA's totals and by each company's own filings, and scores the fit on
borders it never saw.

    python3 -B web/scripts/national/fit.py [FOLDER]

Run it after build.py, on the files that wrote; it needs nothing else. Gas goes where contracts and compressors send it, and
not only where it is easiest, and the reported flows say something about where that is. So each run over a border gets a
drive, found together with the flows: the flows still balance at every place, and spend the least against friction less what
the drives give. The page's own solver is handed the drives and has to find the same flows (web/flow).

flow.bin.gz gains `drive`, and its `flow` becomes the fitted one. In facts.json each border, and each company's filing for one, gains
`hidden`: what the model says of it when everything reported there, and at a fifth of all the other borders, is kept from the fit.
"""
import json
import os
import sys
from collections import Counter, defaultdict
from multiprocessing import Pool

os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")  # one core to a solve, and as many solves as cores

import gzip
import struct

import numpy as np
from scipy.sparse import csr_matrix, vstack

import build
import check
import filings
import model
from names import key

# What a miss costs against friction. Too little and the reports teach nothing; too much and the flows bend round one border
# to please it, which spoils its neighbours. Hidden borders were missed by 39% with no fit, and with 3e3, 3e4, 1e5, 3e5, 1e6
# and 1e7 by 38, 34, 32, 36, 41 and 51%, over the shuffles seeded 0 and 1. The scores that are published use others. Two years
# that had no part in the choice agree. They were run while Pony Express was still on the gas map: 2023 went from 43% with no
# fit to 31%, and 2024 from 42% to 31%. A limit on how hard one report can pull was tried then too, and gained nothing.
#
# That was with the totals alone. What a company filed says more, since it is about its own line, so it weighs ten times as much. Hidden
# borders were then missed by 18.6% with 2e5 on a total and 2e6 on a filing, 18.7% with 3e5 and 3e6 and 18.9% with 5e5 and 5e6, over the
# shuffles seeded 0, 1 and 6 to 11. The first two are level within the noise, and with the second the flows are nearer to what was filed.
# That was before `model.JOINT`, and it hasn't been chosen again since.
WEIGHT = 3e5
OWN = 3e6
# At a border where EIA's reports leave gas out, no filing says whose line took it, so there each weighs as much as a total. At its full
# weight, all that gas went through the lines of those that filed nothing: 4.7 billion cubic feet a day down one 36-inch line out of New
# Mexico. Hidden borders were missed by 19.2% that way, with 2e5 and 2e6.
SHUFFLES = (2, 3, 4, 5)
FOLDS = 5
WIDTH = {"I": "<u4", "i": "<i4", "H": "<u2", "h": "<i2", "B": "u1", "f": "<f4"}


def unpack(path):
    """A file as build.Packer wrote it: its header, its arrays, and how each was stored."""
    with gzip.open(path) as f:
        raw = f.read()
    n = struct.unpack("<I", raw[8:12])[0]
    head = json.loads(raw[12 : 12 + n])
    arrays, stored = {}, {}
    for name, (at, count, fmt, delta) in head.pop("arrays").items():
        width = np.dtype(WIDTH[fmt]).itemsize
        planes = np.frombuffer(raw, "u1", count * width, 12 + n + at).reshape(width, count)
        v = np.frombuffer(planes.T.tobytes(), WIDTH[fmt])
        if delta:
            v = v.astype(np.int64)
            for s in range(delta):
                v[s::delta] = np.cumsum(v[s::delta])
        arrays[name], stored[name] = v, (fmt, delta)
    return head, arrays, stored


def pack(path, head, arrays, stored):
    p = build.Packer()
    for name, v in arrays.items():
        p.add(name, stored[name][0], v, stored[name][1])
    return p.write(path, head)


def within(points, ring):
    """Which points lie inside a closed ring: a line drawn east from each crosses it an odd number of times."""
    odd = np.zeros(len(points), bool)
    x, y = points[:, 0], points[:, 1]
    for (x0, y0), (x1, y1) in zip(ring, np.roll(ring, -1, axis=0)):
        if y0 != y1:
            odd ^= ((y0 > y) != (y1 > y)) & (x < (x1 - x0) * (y - y0) / (y1 - y0) + x0)
    return odd


class Net:
    """A gas network with the state of every line end, what crossed each border in the year, and what each company filed there.

    places, a, b, k, put   the places, the runs from one to another, their resistance, and the gas put in at each place
    moving, run, sign      the links that carry gas, the run each is part of, and -1 where it is drawn against its run
    first, last            the place at each end of a link, among those that group_put and group_state are for
    owner                  the company of each link"""

    def take(self, truth, filed, because, lost):
        """Takes what was reported, in million cubic feet over the year from the first state of each pair to the second: `truth` for each
        border, `filed` and `because` as `filings.carried` gives them, and `lost`, the part of `truth` that EIA's report leaves out."""
        self.truth, self.filed, self.because = truth, filed, because
        self.raw, self.short = {p: v - lost.get(p, 0) for p, v in truth.items()}, {p for p, v in lost.items() if v}
        self.pairs, self.own_pairs = sorted(truth), sorted(filed)
        self.over = filings.over(self.first, self.last, self.first_state, self.last_state, self.group_state, self.moving)
        self.crossing = self.rows([(None, *p) for p in self.pairs])
        self.own = self.rows(self.own_pairs)

    def rows(self, wanted):
        """What a cubic metre a second in each run adds to each yearly flow wanted: (a company, or None for them all, state, state)."""
        at = {w: i for i, w in enumerate(wanted)}
        rows, cols, vals = [], [], []
        for i, s, t in self.over:
            for o in (None, self.owner[i]):
                if (row := at.get((o, min(s, t), max(s, t)))) is not None:
                    rows.append(row)
                    cols.append(self.run[i])
                    vals.append(self.sign[i] * (1 if s < t else -1) / model.M3S)
        return csr_matrix((vals, (rows, cols)), shape=(len(wanted), len(self.k)))

    def solve(self, hidden=(), start=None, reports=True):
        """The flow in each run, and its drive, from all that was reported but at the hidden borders. Without reports only friction decides.
        A filing that has to do with a hidden border is hidden with it."""
        told = None
        if reports:
            hidden = set(hidden)
            every, own = [i for i, p in enumerate(self.pairs) if p not in hidden], [i for i, p in enumerate(self.own_pairs) if not self.because[p] & hidden]
            y = np.array([self.truth[self.pairs[i]] for i in every] + [self.filed[self.own_pairs[i]] for i in own])
            weight = [WEIGHT] * len(every) + [WEIGHT if self.because[self.own_pairs[i]] & self.short else OWN for i in own]
            told = vstack([self.crossing[every], self.own[own]], "csr"), y, np.array(weight)
        q, _, info = model.flows(self.places, self.a, self.b, self.k, self.put, start, reports=told)
        if not info["change"] < 1e-6:
            raise ValueError(f"the flows hadn't settled after {info['rounds']} rounds")
        return q, info["drive"]

    def between(self, q):
        i = self.moving
        got = check.between(q[self.run[i]] * self.sign[i], self.first_state[i], self.last_state[i], self.first[i], self.last[i], self.group_put, self.group_state)
        return {k: got.get(k, 0.0) for k in {*got, *self.pairs}}

    def by_company(self, q):
        return dict(zip(self.own_pairs, (self.own @ q).tolist()))

    def home(self, own):
        """The border whose turn it is to be hidden when a company's filing is scored. Gas that came under the sea has none of its own."""
        return own[1:] if own[1:] in self.truth else min((p for p in self.because[own] if p in self.truth), default=None)


class Built(Net):
    """The gas network of any year, as `gasnet.build` gives it."""

    def __init__(self, n, truth, filed, lost):
        self.moving = np.flatnonzero(n.a != n.b)
        self.places, self.a, self.b, self.k, self.put = n.count, n.a[self.moving], n.b[self.moving], n.k[self.moving], n.put
        self.run, self.sign = np.full(len(n.a), -1), np.ones(len(n.a), int)
        self.run[self.moving] = np.arange(len(self.moving))
        self.first, self.last, self.first_state, self.last_state = n.a, n.b, n.a_state, n.b_state
        self.group_put, self.group_state, self.owner = n.put, n.group_state, n.operator
        gas, because, _ = filings.carried(filed, filings.passed(n))
        self.take(truth, gas, because, lost)


class Shipped(Net):
    """The gas network as the page has it."""

    def __init__(self, folder):
        self.folder = folder
        self.head, self.arrays, self.stored = unpack(f"{folder}/flow.bin.gz")
        lines, l, _ = unpack(f"{folder}/lines.bin.gz")
        with open(f"{folder}/facts.json") as f:
            self.facts = json.load(f)
        f, gas = self.arrays, lines["gas"]
        self.places, self.a, self.b = self.head["places"], f["a"], f["b"]
        self.k, self.put = f["k"].astype(float), f["put"].astype(float)
        self.run, self.sign = f["run"].astype(int) - 1, np.where(f["sign"] == 1, -1, 1)
        self.moving = np.flatnonzero(self.run >= 0)
        first, last = l["a"][:gas], l["b"][:gas]
        state = self.states(lines, l, first, last)
        group = self.tied(first, last, f["before"], len(state))
        self.first, self.last = group[first], group[last]
        self.first_state, self.last_state = state[first], state[last]
        self.group_put = np.zeros(group.max() + 1)
        np.add.at(self.group_put, group[len(state) :], self.put)
        named = [Counter() for _ in self.group_put]
        for g, s in zip(group, state):
            if s:
                named[g][s] += 1
        self.group_state = np.array([c.most_common(1)[0][0] if c else "" for c in named])
        # Million cubic feet over the year, from the first state of each pair to the second.
        named = [key(c["name"]) for c in self.facts["companies"]]
        self.owner = [named[c] for c in l["company"][:gas]]
        self.take(
            {(b["from"], b["to"]): (b["reported"] + b["unreported"]) * 1000 for b in self.facts["borders"]},
            {(f["who"], f["from"], f["to"]): f["filed"] * 1000 for f in self.facts["filed"]},
            {(f["who"], f["from"], f["to"]): {tuple(p) for p in f["because"]} for f in self.facts["filed"]},
            {(b["from"], b["to"]): b["unreported"] * 1000 for b in self.facts["borders"]},
        )

    def states(self, lines, l, first, last):
        """The state each line end lies in. The file gives every link its first end's, or its last end's if that has none."""
        state = np.full(int(max(first.max(), last.max())) + 1, "", "<U2")
        for node, s in zip(first, l["state"]):
            if not state[node]:
                state[node] = lines["states"][s]
        starts = np.zeros(len(state), bool)
        starts[first] = True
        rest = np.flatnonzero(~starts)
        at = l["nodes"].reshape(-1, 2)[rest] * float(lines["unit"])
        with open(f"{self.folder}/states.json") as f:
            for code, rings in json.load(f).items():
                for ring in rings:
                    state[rest[within(at, np.reshape(ring, (-1, 2)) * 100.0)]] = code
        return state

    def tied(self, first, last, before, nodes):
        """The number of the place each line end belongs to, and after them of each place the runs join. Ends the build tied
        together are found again from the runs, whose links follow one another from place to place."""
        order = self.moving[np.lexsort((before[self.moving], self.run[self.moving]))]
        into, out = np.where(self.sign > 0, first, last), np.where(self.sign > 0, last, first)
        ties, was = [], -1
        for i in order:
            r = self.run[i]
            if was < 0 or self.run[was] != r:
                if was >= 0:
                    ties.append((out[was], nodes + self.b[self.run[was]]))
                ties.append((into[i], nodes + self.a[r]))
            else:
                ties.append((into[i], out[was]))
            was = i
        ties.append((out[was], nodes + self.b[self.run[was]]))
        # A metering run between two pressures is no line on the map: both its ends are at one place.
        ties += [(nodes + self.a[r], nodes + self.b[r]) for r in np.setdiff1d(np.arange(len(self.a)), self.run[self.moving])]
        return model.merged(nodes + self.places, ties)


def folds(count, seed):
    """Every number below `count` in one of the folds, each fold a random fifth."""
    order = np.random.default_rng(seed).permutation(count)
    return [sorted(order[f::FOLDS].tolist()) for f in range(FOLDS)]


def hide(net, start, hidden):
    """What the model says of the hidden borders, and of what each company sent over them, when it is fitted to everything else."""
    q, _ = net.solve(hidden, start)
    got, own = net.between(q), net.by_company(q)
    return {p: got[p] for p in hidden}, {o: v for o, v in own.items() if net.home(o) in hidden}


def ready(net, start):
    global NET, START
    NET, START = net, start


def job(hidden):
    return hide(NET, START, hidden)


def guessed(net, start, shuffles=SHUFFLES):
    """What the model says of every border, and of every company's filing, while each was hidden: two lists, with an entry for each shuffle."""
    jobs = [(n, [net.pairs[i] for i in f]) for n, s in enumerate(shuffles) for f in folds(len(net.pairs), s)]
    said, own = [{} for _ in shuffles], [{} for _ in shuffles]
    with Pool(min(8, os.cpu_count()), ready, (net, start)) as pool:
        for (n, _), (borders, companies) in zip(jobs, pool.imap(job, [f for _, f in jobs])):
            said[n].update(borders)
            own[n].update(companies)
    return said, own


def missed(said, filed):
    """The sum of the misses over the sum of what was filed, for the filings that `said` speaks of."""
    return sum(abs(v - filed[o]) for o, v in said.items()) / sum(abs(filed[o]) for o in said)


def scores(net):
    """How far the flows are off, with no fit and at borders hidden from it: against the totals, against EIA's own totals with nothing
    added, and against what each company filed."""
    alone, _ = net.solve(reports=False)
    said, own = guessed(net, alone)
    return {
        "physics_error": round(check.error(net.between(alone), net.truth), 4),
        "error": round(float(np.mean([check.error(s, net.truth) for s in said])), 4),
        "raw_error": round(float(np.mean([check.error(s, net.raw) for s in said])), 4),
        "filed": {"physics_error": round(missed(net.by_company(alone), net.filed), 4), "error": round(float(np.mean([missed(s, net.filed) for s in own])), 4)},
    }


def main(folder):
    net = Shipped(folder)
    alone, _ = net.solve(reports=False)
    fitted, drive = net.solve((), alone)
    said, own = guessed(net, alone)

    def mean(score, over=said):
        return round(float(np.mean([score(s) for s in over])), 4)

    before, after = net.between(alone), net.between(fitted)
    checks = net.facts["checks"]
    checks["error"] = mean(lambda s: check.error(s, net.truth))
    # The same against the reports as they stand, without the gas that they leave out.
    checks["raw_error"] = mean(lambda s: check.error(s, net.raw))
    # And with those borders left out. What the reports lack is worked out from the accounts that the solver starts from, so it could flatter the first.
    sound = {p: v for p, v in net.truth.items() if p not in net.short}
    checks["sound_error"] = mean(lambda s: check.error({p: s.get(p, 0) for p in sound}, sound))
    checks["physics_error"] = round(check.error(before, net.truth), 4)
    checks["fitted_error"] = round(check.error(after, net.truth), 4)
    checks["filed"] |= {
        "error": mean(lambda s: missed(s, net.filed), own),
        "physics_error": round(missed(net.by_company(alone), net.filed), 4),
        "fitted_error": round(missed(net.by_company(fitted), net.filed), 4),
    }
    for b in net.facts["borders"]:
        pair = b["from"], b["to"]
        b["solved"] = round(after[pair] / 1000, 1)
        b["hidden"] = round(float(np.mean([s[pair] for s in said])) / 1000, 1)
    links, solved = defaultdict(set), net.by_company(fitted)
    for i, s, t in net.over:
        links[net.owner[i], min(s, t), max(s, t)].add(i)
    for f in net.facts["filed"]:
        o = f["who"], f["from"], f["to"]
        f["solved"] = round(solved[o] / 1000, 3)
        if net.home(o):
            f["hidden"] = round(float(np.mean([s[o] for s in own])) / 1000, 3)
        f["links"] = sorted(links[o])
    print(json.dumps({"by shuffle": [round(check.error(s, net.truth), 4) for s in said], **{k: checks[k] for k in ("error", "raw_error", "sound_error", "physics_error", "fitted_error", "least_error", "filed")}}))
    net.arrays["flow"], net.arrays["drive"], net.stored["drive"] = fitted, drive, ("f", 0)
    print(pack(f"{folder}/flow.bin.gz", net.head, net.arrays, net.stored), "bytes of flow.bin.gz")
    with open(f"{folder}/facts.json", "w") as f:
        json.dump(net.facts, f, separators=(",", ":"), ensure_ascii=False)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national"))
