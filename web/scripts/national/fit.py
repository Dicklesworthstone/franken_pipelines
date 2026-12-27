"""Fits the national gas flows to what EIA reports crossing the state borders, and scores the fit on borders it never saw.

    python3 -B web/scripts/national/fit.py [FOLDER]

Run it after build.py, on the files that wrote; it needs nothing else. Gas goes where contracts and compressors send it, and
not only where it is easiest, and the reported flows say something about where that is. So each run over a border gets a
drive, found together with the flows: the flows still balance at every place, and spend the least against friction less what
the drives give. The page's own solver is handed the drives and has to find the same flows (web/flow).

flow.bin.gz gains `drive`, and its `flow` becomes the fitted one. In facts.json each border gains `hidden`, what the model
says of it when its report, and a fifth of all the others, are kept from the fit.
"""
import json
import os
import sys
from collections import Counter
from multiprocessing import Pool

os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")  # one core to a solve, and as many solves as cores

import gzip
import struct

import numpy as np
from scipy.sparse import csr_matrix

import build
import check
import model

# What a miss costs against friction. Too little and the reports teach nothing; too much and the flows bend round one border
# to please it, which spoils its neighbours. Hidden borders were missed by 39% with no fit, and with 3e3, 3e4, 1e5, 3e5, 1e6
# and 1e7 by 38, 34, 32, 36, 41 and 51%, over the shuffles seeded 0 and 1. The scores that are published use others. Two years
# that had no part in the choice agree. They were run while Pony Express was still on the gas map: 2023 went from 43% with no
# fit to 31%, and 2024 from 42% to 31%. A limit on how hard one report can pull was tried then too, and gained nothing.
WEIGHT = 1e5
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


class Shipped:
    """The gas network as the page has it, with the state of every line end and what crosses each border."""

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
        self.group_put[group[len(state) :]] = self.put
        named = [Counter() for _ in self.group_put]
        for g, s in zip(group, state):
            if s:
                named[g][s] += 1
        self.group_state = np.array([c.most_common(1)[0][0] if c else "" for c in named])
        # Million cubic feet over the year, from the first state of each pair to the second.
        self.raw = {(b["from"], b["to"]): b["reported"] * 1000 for b in self.facts["borders"]}
        self.truth = {(b["from"], b["to"]): (b["reported"] + b["unreported"]) * 1000 for b in self.facts["borders"]}
        self.pairs = sorted(self.truth)
        self.crossing = self.crossings()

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
        return model.merged(nodes + self.places, ties)

    def crossings(self):
        """B: what a cubic metre a second in each run adds to each border's yearly flow. A place can span a border too."""
        at = {p: i for i, p in enumerate(self.pairs)}
        rows, cols, vals = [], [], []
        for i in self.moving:
            way = [self.group_state[self.first[i]], self.first_state[i], self.last_state[i], self.group_state[self.last[i]]]
            for s, t in zip(way, way[1:]):
                if s and t and s != t and (min(s, t), max(s, t)) in at:
                    rows.append(at[min(s, t), max(s, t)])
                    cols.append(self.run[i])
                    vals.append(self.sign[i] * (1 if s < t else -1) / model.M3S)
        return csr_matrix((vals, (rows, cols)), shape=(len(self.pairs), len(self.k)))

    def solve(self, use=(), start=None):
        """The flow in each run, and its drive, from the reports numbered in `use`."""
        use = list(use)
        reports = (self.crossing[use], np.array([self.truth[self.pairs[u]] for u in use]), WEIGHT) if use else None
        q, _, info = model.flows(self.places, self.a, self.b, self.k, self.put, start, reports=reports)
        if not info["change"] < 1e-6:
            raise ValueError(f"the flows hadn't settled after {info['rounds']} rounds")
        return q, info["drive"]

    def between(self, q):
        i = self.moving
        got = check.between(q[self.run[i]] * self.sign[i], self.first_state[i], self.last_state[i], self.first[i], self.last[i], self.group_put, self.group_state)
        return {k: got.get(k, 0.0) for k in {*got, *self.pairs}}


def folds(count, seed):
    """Every number below `count` in one of the folds, each fold a random fifth."""
    order = np.random.default_rng(seed).permutation(count)
    return [sorted(order[f::FOLDS].tolist()) for f in range(FOLDS)]


def hide(net, start, hidden):
    """What the model says of the hidden borders when it is fitted to all the others."""
    q, _ = net.solve([i for i in range(len(net.pairs)) if i not in set(hidden)], start)
    got = net.between(q)
    return {i: got[net.pairs[i]] for i in hidden}


def ready(folder, start):
    global NET, START
    NET, START = Shipped(folder), start


def job(hidden):
    return hide(NET, START, hidden)


def main(folder):
    net = Shipped(folder)
    alone, _ = net.solve()
    fitted, drive = net.solve(range(len(net.pairs)), alone)
    jobs = [(s, f) for s in SHUFFLES for f in folds(len(net.pairs), s)]
    with Pool(min(8, os.cpu_count()), ready, (folder, alone)) as pool:
        answers = pool.map(job, [f for _, f in jobs], chunksize=1)
    said = {s: {} for s in SHUFFLES}
    for (s, _), got in zip(jobs, answers):
        said[s].update({net.pairs[i]: v for i, v in got.items()})
    before, after = net.between(alone), net.between(fitted)
    checks = net.facts["checks"]
    checks["error"] = round(float(np.mean([check.error(said[s], net.truth) for s in SHUFFLES])), 4)
    # The same against the reports as they stand, without the gas that they leave out.
    checks["raw_error"] = round(float(np.mean([check.error(said[s], net.raw) for s in SHUFFLES])), 4)
    # And with those borders left out. What the reports lack is worked out from the accounts that the solver starts from, so it could flatter the first.
    sound = [p for p in net.truth if net.truth[p] == net.raw[p]]
    checks["sound_error"] = round(float(np.mean([check.error({p: said[s].get(p, 0) for p in sound}, {p: net.truth[p] for p in sound}) for s in SHUFFLES])), 4)
    checks["physics_error"] = round(check.error(before, net.truth), 4)
    checks["fitted_error"] = round(check.error(after, net.truth), 4)
    for b in net.facts["borders"]:
        pair = b["from"], b["to"]
        b["solved"] = round(after[pair] / 1000, 1)
        b["hidden"] = round(float(np.mean([said[s][pair] for s in SHUFFLES])) / 1000, 1)
    print(json.dumps({"by shuffle": [round(check.error(said[s], net.truth), 4) for s in SHUFFLES], **{k: checks[k] for k in ("error", "raw_error", "sound_error", "physics_error", "fitted_error", "least_error")}}))
    net.arrays["flow"], net.arrays["drive"], net.stored["drive"] = fitted, drive, ("f", 0)
    print(pack(f"{folder}/flow.bin.gz", net.head, net.arrays, net.stored), "bytes of flow.bin.gz")
    with open(f"{folder}/facts.json", "w") as f:
        json.dump(net.facts, f, separators=(",", ":"), ensure_ascii=False)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national"))
