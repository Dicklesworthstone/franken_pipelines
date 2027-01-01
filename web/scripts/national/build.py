"""Builds the national map's data from files already on disk.

    python3 -B web/scripts/national/build.py TWIN SOURCES [OUT]

TWIN is the research twin's folder (EIA lines and gas accounts, PHMSA reports, Census outlines); SOURCES holds the compressor
stations and terrain tiles. Writes to web/data/national by default:

  lines.bin.gz   every mapped line of the four products, cut at its joins, with its company, state, miles and pipe size, and the
                 document that says how high the pressure in it may go, if there is one
  flow.bin.gz    the gas network as the solver takes it, with what enters and leaves, how much pressure each place may hold, and
                 the year's solved flows
  states.json    the lower 48's outlines (Census Bureau)
  facts.json     companies, stations, state-to-state flows as reported and as solved, sources, and the build's own checks

Then fit.py fits the flows in flow.bin.gz to the reported ones, and adds its scores to facts.json.

The format of the .bin.gz files is that of the franken_railroads national map ("FRRNET2"), and so is the code that reads it.
"""
import gzip
import json
import math
import os
import re
import struct
import sys
from collections import Counter, defaultdict
from datetime import date

import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components

import check
import facts
import filings
import gasnet
import model
import network
import pressures
import stations
import ties
from names import FAMILY, key, spoken
from network import MILE, albers

UNIT = 10  # metres to one step of a stored position
TOLERANCE = 60  # metres a drawn line may leave its source by
AT_END = MILE / 2  # metres. A station this near an end of its link is put at that end, and two this near each other are at one place
# The same for an end where lines meet. One station in four is further than this from its own line as EIA draws it, so the drawing can't say
# that one this near a joint isn't at it. Stations are built where lines meet, to raise what all of them bring.
AT_JOINT = 2 * MILE
# How fast it gets less likely that a station is on a line the further off EIA draws it, metres: by e for each of these. It is how far
# stations are from the nearest line of their own on average, and the half and nine tenths of them in `stations.ON_LINE` say much the same.
ASTRAY = 1.25 * MILE
# Watts that take a cubic metre of gas a second to twice its pressure, the most that one station does: `compression` in web/flow/src/pipe.rs.
DOUBLING = model.RHO * model.ZRT / 0.231 * (2**0.231 - 1) / 0.8
HP = 745.69987  # watts
LAYERS = network.LAYERS


class Packer:
    """Little-endian arrays after a JSON header, gzipped. An array may be stored as differences from the value `delta`
    places before it, and wider numbers are stored a byte plane at a time, which lets gzip find the repeats."""

    def __init__(self):
        self.parts, self.size, self.index = [], 0, {}

    def add(self, name, fmt, values, delta=0):
        kind = {"I": "<u4", "i": "<i4", "H": "<u2", "h": "<i2", "B": "u1", "f": "<f4"}[fmt]
        v = np.asarray(values)
        if fmt != "f":
            low, high = (int(v.min()), int(v.max())) if len(v) else (0, 0)
            if low < np.iinfo(kind).min or high > np.iinfo(kind).max:
                raise ValueError(f"{name} runs from {low} to {high}, beyond {fmt}")
            v = v.astype(np.int64)
            if delta:
                v = np.concatenate([v[:delta], v[delta:] - v[:-delta]])
                fmt = {"I": "i", "H": "h"}.get(fmt, fmt)
                kind = {"I": "<u4", "i": "<i4", "H": "<u2", "h": "<i2", "B": "u1"}[fmt]
                if len(v) and (v.min() < np.iinfo(kind).min or v.max() > np.iinfo(kind).max):
                    raise ValueError(f"{name}'s differences don't fit {fmt}")
        data = v.astype(kind)
        raw = np.frombuffer(data.tobytes(), "u1").reshape(-1, data.itemsize).T.tobytes()
        self.index[name] = [self.size, len(v), fmt, delta]
        raw += b"\0" * (-len(raw) % 4)
        self.parts.append(raw)
        self.size += len(raw)

    def write(self, path, header):
        head = json.dumps({**header, "arrays": self.index}, separators=(",", ":")).encode()
        head += b" " * (-(12 + len(head)) % 4)
        data = gzip.compress(b"FRRNET2\0" + struct.pack("<I", len(head)) + head + b"".join(self.parts), 9, mtime=0)
        with open(path, "wb") as f:
            f.write(data)
        return len(data)


def thin(points, tol):
    """Douglas-Peucker on projected points, keeping both ends."""
    keep, stack = {0, len(points) - 1}, [(0, len(points) - 1)]
    p = np.asarray(points)
    while stack:
        i, j = stack.pop()
        if j - i < 2:
            continue
        a, d = p[i], p[j] - p[i]
        w = p[i + 1 : j] - a
        l2 = d @ d
        u = np.clip(w @ d / l2, 0, 1) if l2 else np.zeros(len(w))
        far = np.hypot(*(w - u[:, None] * d).T)
        k = int(far.argmax())
        if far[k] > tol:
            k += i + 1
            keep.add(k)
            stack += [(i, k), (k, j)]
    return [points[k] for k in sorted(keep)]


def reports(layer, drawn, sizes, barrels):
    """The PHMSA reports behind the operators of one liquids product. Operators that share a report share its pipe, or it
    would be drawn once for each of them. A line can be reported under another product than the map has it in: Enbridge
    reports Line 5 as crude, and the map draws it with the gas liquids.

    A volume is for a whole report, so it counts only if most of the pipe it went through is in the states where the map draws
    those operators. Marathon's gas liquids move in Texas, and the map has only its lines in Illinois, Indiana and Ohio.

    drawn    {operator: the states the map draws it in}
    barrels  as `facts.barrel_miles` gives them

    Returns {operator: pool}, {pool: {state: {inches: miles}}}, the same for the pool's other products, and {operator: (barrels
    a day, year)}, the average over the pipe of those whose volume is known and the oldest report it is from.
    """
    products = [layer] + [l for l in LAYERS[1:] if l != layer]
    # Only a line matched for this very product can have its whole report under another one.
    family = {o: [k for k in FAMILY.get((layer, o), FAMILY.get(o, [o])) if any((l, k) in sizes for l in (products if (layer, o) in FAMILY else [layer]))] for o in drawn}
    pools = {}
    for mine in filter(None, family.values()):
        joined = set(mine).union(*(p for p in pools.values() if p & set(mine)))
        pools.update(dict.fromkeys(joined, joined))
    pool = {o: " + ".join(sorted(pools[mine[0]])) for o, mine in family.items() if mine}
    reported, other, moved = {}, {}, {}
    for name in set(pool.values()):
        reported[name], other[name] = defaultdict(Counter), defaultdict(Counter)
        for k in name.split(" + "):
            for l in products:
                for s, v in sizes.get((l, k), {}).items():
                    (reported if l == layer else other)[name][s].update(v)
    for o, mine in family.items():
        said = [(next(l for l in products if (l, k) in sizes), k) for k in mine]
        here = set().union(*(drawn[p] for p in pool if pool[p] == pool.get(o)))
        told = []
        for volume, places, year in (barrels[at] for at in said if at in barrels):
            pipe = sum(facts.whole(places).values())
            if sum(sum(v.values()) for s, v in places.items() if s in here) > pipe / 2:
                told.append((volume, pipe, year))
        if told:
            moved[o] = sum(v for v, *_ in told) / sum(p for _, p, _ in told) / 365, min(y for *_, y in told)
    return pool, reported, other, moved


def liquid(twin, layer, lines, states, sizes, barrels):
    """One liquids product: its links, with a size for each. No one reports how these lines divide their flow, so a line is
    taken to be busy if it lies between many of its product's line ends."""
    nodes, links, joins = network.join(lines)
    miles = np.array([network.length(p) for *_, p in links])
    operator = np.array([key(lines[l[0]].operator) for l in links])
    a, b = np.array([l[1] for l in links]), np.array([l[2] for l in links])
    ends = np.flatnonzero(np.bincount(np.concatenate([a, b]), minlength=len(nodes)) == 1)
    group = model.merged(len(nodes), zip(a, b))
    rng, busy = np.random.default_rng(20261223), np.zeros(len(links))
    moving = a != b
    for _ in range(16):
        put = np.zeros(len(nodes))
        put[ends] = rng.normal(size=len(ends))
        for g in np.unique(group[ends]):
            mine = ends[group[ends] == g]
            put[mine] -= put[mine].mean()
        q, _, _ = model.flows(len(nodes), a[moving], b[moving], np.maximum(miles[moving], 0.01), put, tolerance=1e-4)
        busy[moving] += np.abs(q)
    nodes, links, whole, state = network.at_borders(nodes, links, states)
    miles, operator, busy = network.shared(miles, whole, links), operator[whole], busy[whole]
    a, b = np.array([l[1] for l in links]), np.array([l[2] for l in links])
    everyone = sum((facts.whole(v) for (l, _), v in sizes.items() if l == layer), Counter())
    drawn = {o: {s for s, p in zip(state, operator.tolist()) if p == o} for o in np.unique(operator).tolist()}
    pool, reported, other, moved = reports(layer, drawn, sizes, barrels)
    filer = [pool.get(o, "") for o in operator.tolist()]
    owner, stocked = model.stocks(filer, state, miles, reported, everyone, other)
    # The lines with a listed size have that one, and the rest share out what is left.
    inches, strands, _, by = facts.listed(layer, links)
    guess, stocked = inches == 0, model.left(stocked, owner, miles, inches, strands)
    inches[guess], strands[guess] = model.diameters(busy[guess], a[guess], b[guess], miles[guess], owner[guess], stocked)
    return nodes, links, joins, miles, operator, inches, strands, np.where(guess, owner != "", by), moved, state


class Beside:
    """Finds the nearest point of a company's own lines, whether or not the drawing has a corner there."""

    def __init__(self, operator, lines):
        spans = defaultdict(list)
        for i, points in enumerate(lines):
            xy = [albers(*p) for p in points]
            miles = [0.0]
            for p, q in zip(xy, xy[1:]):
                miles.append(miles[-1] + math.dist(p, q))
            spans[operator[i]] += [(*p, *q, u, v, miles[-1], i) for p, q, u, v in zip(xy, xy[1:], miles, miles[1:])]
        self.spans = {o: np.array(rows) for o, rows in spans.items()}

    def nearest(self, companies, at):
        """(metres off, line, how far along it from 0 to 1) for the nearest line of any of the companies, or None."""
        return min(self.about(companies, at), default=None)

    def about(self, companies, at, reach=np.inf):
        """The same for every line of theirs within reach."""
        found = []
        for o in dict.fromkeys(companies):
            if o not in self.spans:
                continue
            p, q, (u, v, whole, line) = self.spans[o][:, :2], self.spans[o][:, 2:4], self.spans[o][:, 4:].T
            way = q - p
            long = (way**2).sum(axis=1)
            t = np.clip(np.divide(((np.asarray(at) - p) * way).sum(axis=1), long, out=np.zeros(len(long)), where=long > 0), 0, 1)
            off = np.hypot(*(p + t[:, None] * way - at).T)
            order = np.lexsort((off, line))
            first = order[np.unique(line[order], return_index=True)[1]]
            found += [(float(off[k]), int(line[k]), float((u[k] + t[k] * (v[k] - u[k])) / whole[k]) if whole[k] else 0.0) for k in first if off[k] <= reach]
        return found


def on_line(beside, at, lines, reach, alone=True, watts=0, carries=None):
    """Which of its owners' lines a station is on: the likeliest within reach, or, further off, the only owner's about. The nearest is the
    likeliest until the machines are known. Sixty thousand horsepower isn't on a 4-inch branch half a mile off, with the trunk line that the
    branch feeds a mile behind it: a line is as likely as its distance makes it, times the share of the power that its gas could take."""
    at = albers(*at)
    near = sorted((f, line) for line in dict.fromkeys(lines) if (f := beside.nearest((line,), at)) and f[0] <= max(reach, stations.ALONE * alone))
    if not near or near[0][0][0] > reach and len(near) > 1:
        return None
    if not watts:
        return near[0][0]
    about = beside.about([line for _, line in near], at, max(reach, near[0][0][0]))
    return max(about, key=lambda f: (min(1, DOUBLING * abs(carries[f[1]]) / watts) * math.exp((near[0][0][0] - f[0]) / ASTRAY), -f[0]))


def away(n, link, at):
    """How far a point is from a link, metres."""
    return Beside([0], [n.links[link][3]]).nearest([0], albers(*at))[0]


def stood(n, standing):
    """Finds where each station stands on its own company's line, and cuts the line there. By now the gas is shared out and every pipe has
    its size, and a cut changes neither: it only lets the pressure be raised where it really is. Returns {station: (metres off, link, node)}
    and, for each link that the cuts added, the one it was part of. A station that only its second record puts on a line takes its place."""
    beside = Beside(n.operator, [points for *_, points in n.links])
    meet = np.bincount(n.group[np.array([l[1:3] for l in n.links])].ravel(), minlength=n.count)
    spots, marks = {}, defaultdict(list)
    for i, s in enumerate(standing):
        does = {"watts": (s.get("hp") or 0) * HP, "carries": n.q}
        found = on_line(beside, s["at"], s["lines"], s["reach"], s["from"] == stations.EPA, **does)
        if "or" in s and (not found or found[0] > stations.SURE):
            other = on_line(beside, s["or"]["at"], s["or"]["lines"], s["or"]["reach"], **does)
            if other and (not found or other[0] < found[0]):
                found = other
                s |= {"at": s["or"]["at"], "line": s["or"]["line"]}
        if not found:
            continue
        metres, link, along = found
        xy = np.array([albers(*p[:2]) for p in n.links[link][3]])
        gone = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(xy, axis=0).T))])
        at = along * gone[-1]
        # How much room there is to each end, over what a station needs to stand on its own.
        room = [far / (AT_JOINT if meet[n.group[node]] > 2 else AT_END) for far, node in zip((at, gone[-1] - at), n.links[link][1:3])]
        spots[i] = metres, link, n.links[link][1 + int(np.argmin(room))]
        if min(room) >= 1:
            k = min(int(np.searchsorted(gone, at, "right")) - 1, len(gone) - 2)
            marks[link].append((at, k, (at - gone[k]) / (gone[k + 1] - gone[k]), i))
    nodes, parent, pieces = len(n.nodes), [], {}
    for link, rows in marks.items():
        cuts, whose, last = [], {}, -np.inf
        for at, k, share, i in sorted(rows):
            if at - last >= AT_END:
                cuts.append((k, share, i))
                last, first = at, i
            whose[i] = first
        were = len(n.links)
        where = ties.cut(n.nodes, n.links, {link: cuts})
        parent += [link] * (len(n.links) - were)
        pieces[link] = link, *range(were, len(n.links))
        spots |= {i: (spots[i][0], link, where[first]) for i, first in whose.items()}
    # Each is on the piece that its place is an end of, one that was at the line's end before it was cut among them, and that it stands by.
    for i, (metres, link, node) in spots.items():
        ends = [j for j in pieces.get(link, (link,)) if node in n.links[j][1:3]]
        spots[i] = metres, min(ends, key=lambda j: away(n, j, standing[i]["at"])) if len(ends) > 1 else ends[0], node
    made = len(n.nodes) - nodes
    n.state = np.concatenate([n.state, n.states.of([p[:2] for p in n.nodes[nodes:]])]) if made else n.state
    n.group = np.concatenate([n.group, n.count + np.arange(made)])
    n.group_state = np.concatenate([n.group_state, n.state[nodes:]])
    n.count += made
    n.put, n.months = np.concatenate([n.put, np.zeros(made)]), [np.concatenate([m, np.zeros(made)]) for m in n.months]
    whole = n.miles
    for name in ("miles", "inches", "strands", "mix", "known", "operator", "k", "q"):
        v = getattr(n, name)
        setattr(n, name, np.concatenate([v, v[parent]]) if parent else v)
    long = np.array([network.length(points) for *_, points in n.links])
    of = np.concatenate([np.arange(len(whole)), np.array(parent, int)])
    share = np.divide(long, np.bincount(of, weights=long)[of], out=np.ones(len(of)), where=np.isin(of, parent))
    n.miles, n.k = n.miles * share, n.k * share
    ends = np.array([l[1:3] for l in n.links])
    (n.a, n.b), (n.a_state, n.b_state) = n.group[ends].T, n.state[ends].T
    return spots, parent


SAME = 0.9  # Pipes whose limits are nearer than this meet as they are, and all of them keep to the lowest.


def reduced(n, stations):
    """The gas network with every plain joint taken out: a run of links with nothing entering, leaving or pumping between
    them, and no change in how high its pressure may go, carries one flow. Returns the short network and where each link lies in it.

    A run that comes back to the place it left is cut in two halfway round, because a run has to join two places."""
    moving = np.flatnonzero(n.a != n.b)
    beside = defaultdict(list)
    for i in moving:
        beside[n.a[i]].append(i)
        beside[n.b[i]].append(i)
    used = np.any([n.put, *n.months], axis=0)
    fixed = {g for g, mine in beside.items() if len(mine) != 2 or used[g] or g in stations or mine[0] == mine[1] or min(n.limit[mine]) < SAME * max(n.limit[mine])}
    while True:
        runs, run, sign, before, halfway = walked(n, moving, beside, fixed)
        if not halfway:
            break
        fixed |= halfway
    places = sorted(fixed)
    number = {g: k for k, g in enumerate(places)}
    return places, [(number[s], number[t], *rest) for s, t, *rest in runs], run, sign, before


def levels(n, places, runs, run):
    """Cuts each place where pipe of different limits meets into one place for every level of pressure, with a short metering run
    down from each to the next, as wide as all the pipe below it: that is where a regulator stands. Returns the places, the runs, the
    most that each place may hold in lb/in², and {place: its levels, the lowest first}. The lowest keeps the place's number."""
    on = run >= 0
    least = np.full(len(runs), np.inf)
    np.minimum.at(least, run[on], n.limit[on])
    meet = [[] for _ in places]
    for r, (a, b, *_) in enumerate(runs):
        meet[a].append((least[r], r, 0))
        meet[b].append((least[r], r, 1))
    places, runs, tops, cut = list(places), [list(r) for r in runs], [0.0] * len(places), {}
    for g, mine in enumerate(meet):
        steps, widest, over = [g], [[]], [0.0]
        for limit, r, end in sorted(mine):
            if limit * SAME > (tops[steps[-1]] or limit):
                steps.append(len(places))
                places.append(places[g])
                tops.append(limit)
                widest.append([])
                over.append(0.0)
            tops[steps[-1]] = tops[steps[-1]] or limit
            _, _, _, _, flow, bore, pipes = runs[r]
            widest[-1].append((bore, pipes))
            over[-1] += flow if end else -flow
            runs[r][end] = steps[-1]
        if len(steps) == 1:
            continue
        cut[g] = steps
        # What the place takes in or gives out goes by the same rule as `placed`.
        gives = -sum(over)
        over[-1 if gives > 0 else 0] += gives
        for j in range(len(steps) - 1):
            under = [w for level in widest[: j + 1] for w in level]
            bore = max(under)[0]
            pipes = sum((b / bore) ** 2.5 * many for b, many in under)
            volume = bore**2 * math.pi / 4 * model.SHORTEST * MILE * pipes
            runs.append([steps[j + 1], steps[j], float(model.drag(bore, 0, pipes, 2)), volume, sum(over[j + 1 :]), bore, pipes])
    return places, runs, tops, cut


def placed(put, places, cut):
    """The gas put in at each place, from that of each place of the whole network: where one was cut into levels, gas enters at the
    highest and is taken from the lowest."""
    out = np.asarray(put)[..., places]
    for steps in cut.values():
        v = out[..., steps[0]].copy()
        out[..., steps] = 0
        out[..., steps[-1]] = np.maximum(v, 0)
        out[..., steps[0]] += np.minimum(v, 0)
    return out


def lifted(n, places, runs, run, cut, g, link, watts=0, off=lambda link: 0):
    """The level of a cut place that a compressor station pushes gas into, and the link it belongs to there: the one it stands by, or if that
    is on another level, the one of its company's that is the least `off`. It is the highest level that the company's own pipe is on, but not
    one with next to no gas for the station: there the gas could take half as much of its power as on any other, or more."""
    ours = np.flatnonzero((run >= 0) & ((n.a == g) | (n.b == g)) & (n.operator == n.operator[link]))
    on = defaultdict(list)
    for i in ours:
        for end in runs[run[i]][:2]:
            if places[end] == g:
                on[end].append(int(i))
    if not on:
        return max(cut, key=cut.index), link
    # What passes a level is what its lines bring or what they take away, whichever is more.
    into = {end: [n.q[i] * (1 if n.b[i] == g else -1) for i in links] for end, links in on.items()} if watts else {}
    passes = {end: max(sum(max(v, 0) for v in q), sum(max(-v, 0) for v in q)) for end, q in into.items()}
    takes = {end: min(1, DOUBLING * passes[end] / watts) if watts else 1 for end in on}
    level = max((end for end in on if takes[end] >= max(takes.values()) / 2), key=cut.index)
    return level, link if link in on[level] else min(on[level], key=off)


def calendar(n, places, cut, path):
    """Each month's gas at every place of the short network, and the country's stores: what each holds, what it gives or takes
    each month, and how full its state's stores are when the month ends. Volumes are in million cubic feet, a day's or in all."""
    states = sorted(n.account)
    by = [{s: n.year.account(s, m) for s in states} for m in range(1, 13)]
    total = {way: Counter() for way in ("gave", "took")}
    for f in n.stores:
        for way in total:
            total[way][f["state"]] += f[way]
    stores = []
    for f in n.stores:
        s = f["state"]
        if s not in n.account or not (f["holds"] or f["gave"] or f["took"]):
            continue
        x, y = albers(*f["at"])
        part = {way: f[way] / total[way][s] if total[way][s] else 0 for way in total}
        entry = {"name": spoken(f["name"], short=True) if len(f["name"]) > 3 else f["name"], "company": spoken(f["operator"], short=True), "state": s, "x": round(x / UNIT), "y": round(y / UNIT), "holds": round(f["holds"]), "rock": f["rock"], "net": [round((a[s]["gave"] * part["gave"] - a[s]["took"] * part["took"]) / d, 2) for a, d in zip(by, facts.DAYS)]}
        for name in ("feet", "since"):
            if f[name]:
                entry[name] = f[name]
        stores.append(entry)
    kinds = {"made": "production", "used": "consumption", "power": "power", "gave": "gave", "took": "took"}
    nation = [{k: round(sum(a[s][name] for s in states) / d) for k, name in kinds.items()} for a, d in zip(by, facts.DAYS)]
    holds = Counter()
    for f in n.stores:
        holds[f["state"]] += f["holds"]
    full = {s: [round(v) for m in range(1, 13) if (v := n.year.stored(s, m)) is not None] for s in states if holds[s]}
    # A place's twelve figures go side by side, and each keeps 16 of its 24 bits: that packs to a fifth, and a month still
    # balances far closer than the browser's solver asks.
    put = placed(n.months, places, cut).astype("<f4").T.ravel()
    p = Packer()
    p.add("put", "f", ((put.view("<u4") + np.uint32(0x80)) & np.uint32(0xFFFFFF00)).view("<f4"))
    return p.write(path, {**network.CREDIT, "year": facts.YEAR, "places": len(places), "days": facts.DAYS, "stores": stores, "nation": nation, "holds": {s: round(v) for s, v in holds.items() if s in n.account}, "stored": {s: v for s, v in full.items() if len(v) == 12}})


def walked(n, moving, beside, fixed):
    """The runs between fixed places, where each link lies in them, and the place halfway round any run that is a circle."""
    run, sign, before = np.full(len(n.links), -1), np.zeros(len(n.links), int), np.zeros(len(n.links))
    runs, halfway = [], set()

    def walk(start, i):
        at, total, volume, bore, pipes, mine, passed = start, 0.0, 0.0, 0.0, 0.0, [], []
        while True:
            s = 1 if n.a[i] == at else -1
            run[i], sign[i], before[i] = len(runs), s, total
            total += n.k[i]
            pipe = n.mix[i][n.mix[i] > 0] if n.mix[i].any() else np.full(n.strands[i], n.inches[i])
            volume += (model.bore(pipe) ** 2).sum() * math.pi / 4 * max(n.miles[i], model.SHORTEST) * MILE
            bore += n.k[i] * model.bore(n.inches[i])
            pipes += n.k[i] * n.strands[i]
            mine.append(i)
            at = n.b[i] if s == 1 else n.a[i]
            if at in fixed or at == start:
                break
            passed.append(at)
            i = next(j for j in beside[at] if run[j] < 0)
        if at == start:
            halfway.add(passed[len(passed) // 2])
        runs.append((start, at, total, volume, n.q[mine[0]] * sign[mine[0]], bore / total, pipes / total))

    for g in sorted(fixed):
        for i in beside[g]:
            if run[i] < 0:
                walk(g, i)
    for i in moving:  # closed loops with no fixed place on them
        if run[i] < 0:
            fixed.add(n.a[i])
            walk(n.a[i], i)
    return runs, run, sign, before, halfway


def one_piece(n):
    """The share of gas mileage that hangs together in the largest piece of the network."""
    piece = connected_components(coo_matrix((np.ones(len(n.a)), (n.a, n.b)), shape=(n.count, n.count)), directed=False)[1][n.a]
    return float(np.bincount(piece, weights=n.miles).max() / n.miles.sum())


def outlines(states, out):
    """The lower 48's outlines, thinned to a mile, in units of 100 m: for each state its rings, each a flat list of x, y."""
    rings = {}
    for code in states.codes:
        if code in ("AK", "HI", "PR"):
            continue
        for ring in states.outline(code):
            shape = thin([albers(*p) for p in ring], MILE)
            if len(shape) > 3:
                rings.setdefault(code, []).append([round(v / 100) for p in shape for v in p])
    with open(f"{out}/states.json", "w") as f:
        json.dump(rings, f, separators=(",", ":"))


def main(twin, sources, out):
    os.makedirs(out, exist_ok=True)
    outlines(facts.States(twin), out)
    n = gasnet.build(twin, sources)
    ground = facts.Terrain(sources)
    drawn = network.drawing(f"{twin}/Geography.sqlite")
    sizes, barrels = facts.sizes(twin, n.states.names), facts.barrel_miles(twin, n.states.names)

    # Every company once, by its name as written here; the same company can move several products.
    names, company = {}, []

    def of(name):
        said = spoken(name) or "Company not named on the map"
        if said not in names:
            names[said] = len(names)
            company.append({"name": said, "key": key(name), "miles": {}})
        return names[said]

    # A station goes on its own company's line, where one is near enough, and the line is cut there.
    routes = {key(l.operator): l.geo for l in n.lines if l.system and key(l.operator) in stations.PERMITTED}
    standing = stations.everything(sources, routes)
    spots, parent = stood(n, standing)
    limit, document, documents = pressures.limits(n.links, n.a, n.b, n.miles, n.inches, n.operator, sources)
    n.limit = np.where(limit, limit, pressures.USUAL)
    print(f"{n.miles[limit > 0].sum():,.0f} of {n.miles.sum():,.0f} miles of gas line with a published limit, from {len(documents)} documents")

    columns = defaultdict(list)
    nodes, starts, inner = [], [0], []
    kinds = {"Interstate": 1, "Intrastate": 2, "Gathering": 3}
    codes = [""] + sorted(n.states.codes)
    totals, liquids, bands = {}, {}, {"gas": n.report["bands"]}

    def lay(layer, lines, layer_nodes, links, miles, inches, strands, known, state):
        base = len(nodes)
        nodes.extend((round(x / UNIT), round(y / UNIT)) for x, y in (albers(*p[:2]) for p in layer_nodes))
        for i, (line, a, b, points) in enumerate(links):
            shape = thin([albers(*p) for p in points], TOLERANCE)[1:-1]
            inner.extend((round(x / UNIT), round(y / UNIT)) for x, y in shape)
            starts.append(len(inner))
            c = of(lines[line].operator)
            company[c]["miles"][layer] = company[c]["miles"].get(layer, 0) + float(miles[i])
            for name, v in (("a", base + a), ("b", base + b), ("company", c), ("layer", LAYERS.index(layer)), ("kind", kinds.get(lines[line].label, 0)), ("state", codes.index(state[i])), ("miles", round(miles[i] * 1000)), ("inches", round(inches[i])), ("strands", int(strands[i])), ("known", int(known[i])), ("feature", lines[line].feature)):
                columns[name].append(v)

    lay("gas", n.lines, n.nodes, n.links, n.miles, n.inches, n.strands, n.known, [n.state[a] or n.state[b] for _, a, b, _ in n.links])
    # Every set of pipes side by side that aren't alike, the widest first. A link has the number of its own, counted from 1, or 0.
    laid = [tuple(int(d) for d in sizes if d) for sizes in n.mix]
    unlike = sorted(set(laid) - {()}, reverse=True)
    gas_links = len(n.links)
    totals["gas"] = {"features": len({n.lines[l[0]].feature for l in n.links if not n.lines[l[0]].system}), "miles": float(n.miles.sum()), "sized": float(n.miles[n.known > 0].sum()), "listed": float(n.miles[facts.on_list(n.known)].sum()), "limited": float(n.miles[limit > 0].sum())}
    for layer in LAYERS[1:]:
        layer_nodes, links, joins, miles, operator, inches, strands, known, moved, state = liquid(twin, layer, drawn[layer], n.states, sizes, barrels)
        lay(layer, drawn[layer], layer_nodes, links, miles, inches, strands, known, state)
        totals[layer] = {"features": len({l.feature for l in drawn[layer] if not l.system}), "miles": float(miles.sum()), "sized": float(miles[known > 0].sum()), "listed": float(miles[facts.on_list(known)].sum())}
        liquids[layer] = moved
        bands[layer] = joins["bands"]
    for c in company:
        k = c.pop("key")
        c["miles"] = {l: round(m, 1) for l, m in c["miles"].items()}
        flow = {l: liquids[l][k] for l in liquids if k in liquids[l] and l in c["miles"]}
        if flow:
            c["barrels_a_day"] = {l: round(v) for l, (v, _) in flow.items()}
        older = {l: year for l, (_, year) in flow.items() if year != facts.YEAR}
        if older:
            c["barrels_year"] = older

    pumping, listed, at = {}, [], {}
    for i, s in enumerate(standing):
        x, y = albers(*s["at"])
        # One whose name says which line it is on goes by that line's name here.
        ours = next((l.operator for l in n.lines if key(l.operator) == s["line"]), "") if s.get("line") else ""
        entry = {"name": s["said"], "company": spoken(ours or s["who"], short=True), "x": round(x / UNIT), "y": round(y / UNIT)}
        if s["hp"]:
            entry["hp"] = round(s["hp"])
        if s["units"]:
            entry["units"] = s["units"]
        if s["from"]:
            entry["from"] = s["from"]
        if i in spots:
            metres, entry["link"], node = spots[i]
            entry["metres"], at[i] = round(metres), int(n.group[node])
            pumping[at[i]] = pumping.get(at[i], 0) + (s["hp"] or 0)
        listed.append(entry)

    places, runs, run, sign, before = reduced(n, pumping)
    number = {g: k for k, g in enumerate(places)}
    places, runs, tops, cut = levels(n, places, runs, run)
    power = {}
    for i, g in at.items():
        steps = cut.get(number[g])
        k = number[g]
        if steps:
            off = lambda link: away(n, link, standing[i]["at"])
            k, link = lifted(n, places, runs, run, steps, g, listed[i]["link"], (standing[i]["hp"] or 0) * HP, off)
            if link != listed[i]["link"]:
                listed[i] |= {"link": link, "metres": round(off(link))}
        listed[i]["place"] = k
        power[k] = power.get(k, 0) + (standing[i]["hp"] or 0)
    first = np.zeros(n.count, int)
    first[n.group[::-1]] = np.arange(len(n.nodes))[::-1]
    heights = [ground.height(*n.nodes[first[g]][:2]) for g in places]
    low = [h is None for h in heights]
    p = Packer()
    p.add("a", "I", [r[0] for r in runs], 1)
    p.add("b", "I", [r[1] for r in runs], 1)
    p.add("k", "f", [r[2] for r in runs])
    p.add("volume", "f", [r[3] for r in runs])
    p.add("flow", "f", [r[4] for r in runs])
    p.add("bore", "f", [r[5] for r in runs])
    p.add("pipes", "f", [r[6] for r in runs])
    # What enters at each place is read back from the solved flows. The accounts of a small piece cut off from the rest don't
    # balance by themselves, and the solver in the browser refuses a network that takes in more than it gives out.
    enters, through = np.zeros(len(places)), np.array([r[4] for r in runs])
    np.add.at(enters, [r[0] for r in runs], through)
    np.subtract.at(enters, [r[1] for r in runs], through)
    p.add("put", "f", enters)
    p.add("height", "h", [round(max(h, 0)) if h is not None else 0 for h in heights], 1)
    p.add("pumping", "I", [round(power[k]) + 1 if k in power else 0 for k in range(len(places))])
    p.add("top", "H", [int(v) for v in tops])
    p.add("x", "i", [round(albers(*n.nodes[first[g]][:2])[0] / UNIT) for g in places], 1)
    p.add("y", "i", [round(albers(*n.nodes[first[g]][:2])[1] / UNIT) for g in places], 1)
    p.add("run", "I", run + 1, 1)
    p.add("sign", "B", np.where(sign < 0, 1, 0))
    p.add("before", "f", before)
    flow_bytes = p.write(f"{out}/flow.bin.gz", {"places": len(places), "runs": len(runs), "links": gas_links, "unit": UNIT, "year": facts.YEAR, "zrt": model.ZRT, "rho": model.RHO, "rough": model.ROUGH, **network.CREDIT})

    month_bytes = calendar(n, places, cut, f"{out}/months.bin.gz")

    p = Packer()
    for name in ("a", "b"):
        p.add(name, "I", columns[name], 1)
    for name, fmt, delta in (("company", "H", 0), ("layer", "B", 0), ("kind", "B", 0), ("state", "B", 0), ("miles", "I", 0), ("inches", "B", 0), ("strands", "B", 0), ("known", "B", 0), ("feature", "I", 1)):
        p.add(name, fmt, columns[name], delta)
    number = {sizes: i for i, sizes in enumerate(unlike, 1)}
    p.add("mix", "H", [number.get(sizes, 0) for sizes in laid])
    # Which of `limits` in facts.json says how high the pressure in each gas line may go, counted from 1. 0 is none of them.
    p.add("limit", "H", document + 1)
    p.add("istart", "I", starts, 1)
    p.add("inner", "i", np.array(inner).ravel(), 2)
    p.add("nodes", "i", np.array(nodes).ravel(), 2)
    # The drawing has lines that carry no gas now, so its links have other numbers: from each first link here on, they count up from the second.
    ahead = [0, *(np.flatnonzero(np.diff(n.origin) != 1) + 1)]
    origin = [[int(i), int(n.origin[i])] for i in ahead]
    # The box of the lower 48: everything but Alaska's lines.
    xy = np.array(nodes)[[a for a, s in zip(columns["a"], columns["state"]) if codes[s] != "AK"]] * UNIT
    line_bytes = p.write(f"{out}/lines.bin.gz", {**network.CREDIT, "links": len(columns["a"]), "nodes": len(nodes), "gas": gas_links, "drawn": origin, "cut": parent, "mixes": unlike, "unit": UNIT, "layers": LAYERS, "states": codes, "lower48": [int(v) for v in (*xy.min(0), *xy.max(0))]})

    got = check.between(n.q, n.a_state, n.b_state, n.a, n.b, n.put, n.group_state)
    truth, room, lost = check.reported(twin, n.states.names, n.account)
    everything = filings.read(sources, facts.YEAR)
    filed, because, unplaced = filings.carried(everything, filings.passed(n))
    balance = {str(s): n.put[n.group_state == s].sum() / model.M3S for s in np.unique(n.group_state) if s}
    totals["year"] = facts.YEAR
    body = {
        "built": date.today().isoformat(),
        "year": facts.YEAR,
        "totals": {k: {a: round(b, 1) for a, b in v.items()} if isinstance(v, dict) else v for k, v in totals.items()},
        "companies": company,
        "stations": listed,
        # The documents that say how high the pressure in a gas line may go, lb/in². With nobody named in `by`, it is a company's own
        # report to PHMSA of something that went wrong on the line.
        "limits": documents,
        "states": {c: n.states.names[c] for c in n.states.codes},
        # From the first state to the second, in billion cubic feet over the year. `unreported` is what EIA's report leaves out by its own accounts.
        "borders": [{"from": s, "to": t, "reported": round((truth.get((s, t), 0) - lost.get((s, t), 0)) / 1000, 1), "unreported": round(lost.get((s, t), 0) / 1000, 1), "solved": round(got.get((s, t), 0) / 1000, 1), "capacity": round(room.get((s, t), 0))} for s, t in sorted({*truth, *got}) if abs(truth.get((s, t), 0)) + abs(got.get((s, t), 0)) > 500],
        # What each company filed that its line carried over a border, the same way, and the borders whose filings that comes from.
        "filed": [{"who": str(o), "from": s, "to": t, "filed": round(v / 1000, 3), "because": sorted(because[o, s, t])} for (o, s, t), v in sorted(filed.items())],
        # What EIA lists each company's lines over a border for, the way they can carry more, in million cubic feet a day.
        "rooms": [{"who": str(o), "from": s, "to": t, "room": round(c)} for (o, s, t), c in sorted(n.room.items())],
        "accounts": {s: {k: round(v / 1000, 1) for k, v in a.items()} for s, a in n.account.items()},
        # The part of its state's gas that each of EIA's districts made, in the last year EIA gives it for.
        "districts": {s: {"year": y, "made": {d: round(v, 4) for d, v in parts.items()}} for s, (parts, y) in n.made.items() if parts},
        # Billion cubic feet burned to move the gas. Never given to the solver.
        "pipeline_fuel": round(n.pipeline_fuel / 1000, 1),
        **network.CREDIT,
        # The lines that EIA never drew: what each is called, and whose name it has here.
        "added": [{"name": s, "layer": layer, "company": spoken(o), "route": r, "miles": round(sum(network.length(l.geo) for l in drawn[layer] if l.system == s), 1)}
                  for layer in LAYERS for s, o, r in sorted({(l.system, l.operator, l.route) for l in drawn[layer] if l.system})],
        "checks": {
            "without_a_line": network.shapeless(f"{twin}/Geography.sqlite"),
            "converted": network.converted(f"{twin}/Geography.sqlite", facts.YEAR),
            "in_one_piece": round(one_piece(n), 4),
            "error": round(check.error(got, truth), 4),
            # EIA's state accounts and its border flows don't agree with each other, so no flow could score nothing.
            "least_error": round(check.least(got, truth), 4),
            # The part of all the gas filed at the state lines that some line on the map could have carried there.
            "filed": {"carried": round(1 - sum(f[-1] for f in unplaced) / sum(f[-1] for f in everything), 4)},
            "simple_rule_error": round(check.error(check.shared(balance, room), truth), 4),
            "imbalance": n.solved["imbalance"],
            # For the year and for each month: gas in less gas out as EIA reports them, as a share of all that is used. The use
            # of homes, shops and factories is then scaled to close it.
            "year_off_by": round(float(n.notes["off by"]), 4),
            "months_off_by": [round(v, 4) for v in n.notes["months off by"]],
            "joined": n.report["joins"],
            "joined_by_chance": n.report["by_chance"],
            # For each product: [metres, joins found out to there past the last band, the same by chance].
            "bands": bands,
            "supposed": {"crossings": len(n.crossed), "meetings": len(n.met), "endings": len(n.ended), "gaps": len(n.gaps), "reaches": len(n.far)},
            "stations_on_lines": sum(1 for s in listed if "link" in s),
            "places_without_height": sum(low),
        },
    }
    with open(f"{out}/facts.json", "w") as f:
        json.dump(body, f, separators=(",", ":"), ensure_ascii=False)
    print(json.dumps({"lines.bin.gz": line_bytes, "flow.bin.gz": flow_bytes, "months.bin.gz": month_bytes, "links": len(columns["a"]), "points": len(inner), "places": len(places), "runs": len(runs), "companies": len(company), "totals": body["totals"], "checks": body["checks"]}, indent=1, default=str))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.path.dirname(__file__), "../../data/national"))
