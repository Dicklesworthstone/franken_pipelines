"""Joins the federal pipeline map's separate lines into networks, one for each product.

The map (EIA's natural gas, crude oil, petroleum product and gas-liquids layers) is drawn as 33,659 separate features.
Many lines meet without sharing an endpoint: a branch stops a metre short of the main line it leaves, or on a stretch of
it that has no vertex there. This module finds those meetings, splits the main line at them, and says how each was found:

  shared     the two ends have the same coordinates in the file
  touching   an end lies within 1 m of the other line
  near       an end lies within REACH metres of the other line, and both have the same operator
  exchange   an end lies within EXCHANGE metres of another operator's line: a likely interconnection

The two distances come from `control` below, run on the gas map on 23 December 2026. Out to 60 m, 7,071 loose ends find a line
of their own operator and about 276 would by chance; past that, a third to a half of each further band is chance. For another
operator's line, 87 are found within 1 m against about 9 by chance, and beyond 3 m most are chance.

A crossing is never a join. Two lines that cross on the map with no end there are left apart, because one usually
passes under the other. Nothing is added to a line's length: a join closes a gap in the drawing, not a gap in the pipe.

`control` repeats the search with every loose end moved a few kilometres in a random direction. What it still finds is
found by chance, so it measures how many of the real joins are likely to be false.
"""
import gzip
import json
import math
import os
import random
import sqlite3
from collections import Counter, defaultdict

import numpy as np

LAYERS = ("gas", "crude", "products", "hgl")
# What OpenStreetMap's license asks of every file made with its routes.
CREDIT = {"attribution": "© OpenStreetMap contributors", "license": "Open Database License 1.0, https://opendatacommons.org/licenses/odbl/1-0/"}
ADDED = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national/added.json.gz")
# Lines a layer still shows after they stopped carrying its product. Pony Express was turned from gas to crude oil in 2014: its
# owner, Tallgrass, reports 1,042 miles of crude line to PHMSA and none of gas, EIA's own capacity table has no gas on it, and
# the crude layer draws the same pipe under the owner's name.
CONVERTED = {("gas", "Pony Express Pipeline")}
# And those that carried it for part of the years that `years.py` scores: {(product, operator): the last full year}. Trailblazer reported
# 464 miles of gas line to PHMSA for 2024 and 89 for 2025, and to EIA next to no gas over its borders in 2025. FERC let it give up its gas
# line in 2023, and Rockies Express took on its customers. Since the autumn of 2025 it has moved carbon dioxide from ethanol plants to Wyoming.
UNTIL = {("gas", "Trailblazer Pipeline Co"): 2024}
TOUCH = 1.0
REACH = 60.0
EXCHANGE = 1.0
# The bands of distance the operator's own joins are held to chance in, each reaching to the figure given.
BANDS = (TOUCH, 3.0, 10.0, 20.0, 40.0, REACH)
CELL = 1000.0
MILE = 1609.344

# Albers equal-area conic for the lower 48 (NAD83 parameters), on a sphere of the GRS80 authalic radius. Metres.
# The same projection as the franken_railroads national map (web/scripts/national_data.py there).
R = 6371007.2
P1, P2, LAT0, LON0 = map(math.radians, (29.5, 45.5, 23.0, -96.0))
N = (math.sin(P1) + math.sin(P2)) / 2
C = math.cos(P1) ** 2 + 2 * N * math.sin(P1)
RHO0 = R * math.sqrt(C - 2 * N * math.sin(LAT0)) / N


def albers(lon, lat):
    t = N * (math.radians(lon) - LON0)
    rho = R * math.sqrt(max(0.0, C - 2 * N * math.sin(math.radians(lat)))) / N
    return rho * math.sin(t), RHO0 - rho * math.cos(t)


def lonlat(x, y):
    """The inverse of `albers`."""
    rho = math.hypot(x, RHO0 - y)
    t = math.atan2(x, RHO0 - y)
    return math.degrees(LON0 + t / N), math.degrees(math.asin(max(-1.0, min(1.0, (C - (rho * N / R) ** 2) / (2 * N)))))


def between(a, b, t):
    """The point a share t of the way from a to b, straight on the map, where every meeting and crossing is measured."""
    (x, y), (u, v) = albers(*a), albers(*b)
    return lonlat(x + (u - x) * t, y + (v - y) * t)


def miles(a, b):
    """Great-circle miles between two (lon, lat) points."""
    la, lb = math.radians(a[1]), math.radians(b[1])
    h = math.sin((lb - la) / 2) ** 2 + math.cos(la) * math.cos(lb) * math.sin(math.radians(b[0] - a[0]) / 2) ** 2
    return 2 * R * math.asin(min(1.0, math.sqrt(h))) / MILE


class Line:
    """One drawn part of one feature: its operator, its lon/lat points and the same points on the map. `system` and `since` are the
    name and the first full year of one that EIA hasn't drawn, `route` whose route it is, and `inches` its size where that comes with it,
    `by` whose word.
    `until` is the last full year in which it carried its product."""

    __slots__ = ("layer", "feature", "part", "operator", "label", "geo", "xy", "system", "since", "until", "inches", "by", "route")

    def __init__(self, layer, feature, part, operator, label, geo, system="", since=0, inches=0, by="FERC", route=""):
        self.layer, self.feature, self.part, self.operator, self.label = layer, feature, part, operator, label
        self.system, self.since, self.inches, self.by, self.route = system, since, inches, by, route
        self.until = UNTIL.get((layer, operator), float("inf"))
        self.geo = [tuple(p) for p in geo]
        self.xy = [albers(*p) for p in self.geo]


def whole(operator, label):
    """EIA's fuels layer cuts the first word off one operator, and keeps it in the line's label."""
    return f"{label.upper()} {operator}" if operator == "MIDSTREAM PARTNERS" and label else operator


def load(path):
    """Every usable line of the four layers, read without writing to the database."""
    db = sqlite3.connect(f"file:{path}?mode=ro&immutable=1", uri=True)
    about = {(l, f): (whole(o or "", n or ""), n or "") for l, f, o, n in db.execute("SELECT layer, feature, operator, label FROM features")}
    lines = {layer: [] for layer in LAYERS}
    for layer, feature, part, coordinates in db.execute("SELECT layer, feature, part, coordinates FROM line_parts ORDER BY layer, feature, part"):
        points = json.loads(coordinates) if coordinates else []
        if len(points) > 1 and (layer, about[layer, feature][0]) not in CONVERTED:
            lines[layer].append(Line(layer, feature, part, *about[layer, feature], points))
    db.close()
    return lines


def drawing(path, added=ADDED):
    """The same with the large lines that EIA never drew, which `added.py` writes."""
    lines = load(path)
    last, number = {layer: max((l.feature for l in some), default=0) for layer, some in lines.items()}, {}
    with gzip.open(added) as f:
        for part, one in enumerate(json.load(f)["lines"]):
            # Each is one feature of its layer, numbered on from EIA's.
            feature = last[one["layer"]] + number.setdefault(one["system"], len(number) + 1)
            lines[one["layer"]].append(Line(one["layer"], feature, part, one["operator"], one["label"], one["points"], one["system"], one["since"], one.get("inches", 0), one.get("by", "FERC"), one.get("route", "")))
    return lines


def meetings(added=ADDED):
    """Where those lines are known to meet others: [(the place on it, the other company, how many metres off that one's lines may be drawn)]."""
    with gzip.open(added) as f:
        return [(tuple(m["at"]), m["company"], m["within"]) for m in json.load(f).get("meets", [])]


def shapeless(path):
    """How many features the federal map lists with no line to draw."""
    db = sqlite3.connect(f"file:{path}?mode=ro&immutable=1", uri=True)
    (every,), (drawn,) = db.execute("SELECT count(*) FROM features").fetchone(), db.execute("SELECT count(DISTINCT layer || ' ' || feature) FROM line_parts WHERE json_array_length(coordinates) > 1").fetchone()
    db.close()
    return every - drawn


def converted(path, year):
    """How many drawn features the map of a year leaves out because the line carried something else by then."""
    db = sqlite3.connect(f"file:{path}?mode=ro&immutable=1", uri=True)
    drawn = db.execute("SELECT DISTINCT f.layer, f.feature, f.operator FROM features f JOIN line_parts p ON p.layer = f.layer AND p.feature = f.feature WHERE json_array_length(p.coordinates) > 1").fetchall()
    db.close()
    return sum((layer, operator) in CONVERTED or year > UNTIL.get((layer, operator), year) for layer, _, operator in drawn)


def nearest(p, a, b):
    """Distance from p to the segment a-b, and how far along it (0 to 1) the nearest point lies."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    l2 = dx * dx + dy * dy
    t = max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2)) if l2 else 0.0
    return math.hypot(a[0] + t * dx - p[0], a[1] + t * dy - p[1]), t


def segments(lines):
    """Every segment, listed under each CELL-sized square it passes through."""
    grid = defaultdict(list)
    for i, line in enumerate(lines):
        for k, (a, b) in enumerate(zip(line.xy, line.xy[1:])):
            steps = int(math.hypot(b[0] - a[0], b[1] - a[1]) / (CELL / 2)) + 1
            seen = set()
            for s in range(steps + 1):
                g = (math.floor((a[0] + (b[0] - a[0]) * s / steps) / CELL), math.floor((a[1] + (b[1] - a[1]) * s / steps) / CELL))
                if g not in seen:
                    seen.add(g)
                    grid[g].append((i, k))
    return grid


def loose_ends(lines):
    """The ends that share their exact coordinates with no other line's end: (line, 0 for its first point or 1)."""
    at = defaultdict(set)
    for i, line in enumerate(lines):
        at[line.geo[0]].add(i)
        at[line.geo[-1]].add(i)
    return [(i, e) for i, line in enumerate(lines) for e in (0, 1) if len(at[line.geo[-e]]) == 1]


def meet(lines, grid, i, p):
    """Where a line end at p meets another line: (kind, distance, line, segment, share along it), or None.
    The operator's own lines come first; another operator's line is taken only when none of those is in reach."""
    gx, gy = math.floor(p[0] / CELL), math.floor(p[1] / CELL)
    own = other = None
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for j, k in grid.get((gx + dx, gy + dy), ()):
                if j == i:
                    continue
                d, t = nearest(p, lines[j].xy[k], lines[j].xy[k + 1])
                if lines[j].operator == lines[i].operator:
                    if d <= REACH and (own is None or d < own[0]):
                        own = (d, j, k, t)
                elif d <= EXCHANGE and (other is None or d < other[0]):
                    other = (d, j, k, t)
    if own:
        return ("touching" if own[0] <= TOUCH else "near", *own)
    if other:
        return ("exchange", *other)
    return None


def control(lines, grid, loose, seed=20261223, low=3000.0, high=8000.0):
    """What the loose ends still find after each is moved 3 to 8 km in a random direction."""
    rng = random.Random(seed)
    found = []
    for i, e in loose:
        x, y = lines[i].xy[-e]
        angle, far = rng.uniform(0, 2 * math.pi), rng.uniform(low, high)
        hit = meet(lines, grid, i, (x + far * math.cos(angle), y + far * math.sin(angle)))
        if hit:
            found.append(hit)
    return found


def by_band(found, chance):
    """[metres, joins found, joins found by chance] for each band of BANDS, over the operator's own lines."""
    def tally(hits):
        return Counter(next(b for b in BANDS if h[1] <= b) for h in hits if h[0] != "exchange")

    real, false = tally(found), tally(chance)
    return [[b, real[b], false[b]] for b in BANDS]


class Union:
    def __init__(self):
        self.parent = []

    def add(self):
        self.parent.append(len(self.parent))
        return len(self.parent) - 1

    def find(self, a):
        while self.parent[a] != a:
            self.parent[a] = self.parent[self.parent[a]]
            a = self.parent[a]
        return a

    def join(self, a, b):
        a, b = self.find(a), self.find(b)
        if a != b:
            self.parent[max(a, b)] = min(a, b)


def join(lines):
    """Joins one product's lines. Returns nodes, links and a report.

    nodes   [(lon, lat, kind)], kind being the least certain join made there ("end" where a line simply stops)
    links   [(line index, a, b, [lon/lat points])]: the lines, cut where another line meets them
    """
    grid = segments(lines)
    loose = loose_ends(lines)
    cuts = defaultdict(dict)  # line → {(segment, share): [the ends that meet it there]}
    found = []
    for i, e in loose:
        hit = meet(lines, grid, i, lines[i].xy[-e])
        if hit:
            kind, _, j, k, t = hit
            found.append(hit)
            cuts[j].setdefault((k, t), []).append((i, e, kind))

    union, place, kinds = Union(), [], defaultdict(set)

    def node(p):
        place.append(p)
        return union.add()

    shared = {}
    ends = {}
    for i, line in enumerate(lines):
        for e in (0, 1):
            p = line.geo[-e]
            if p not in shared:
                shared[p] = node(p)
            else:
                kinds[shared[p]].add("shared")
            ends[i, e] = shared[p]
    links = []
    for i, line in enumerate(lines):
        previous, points = ends[i, 0], [line.geo[0]]
        marks = sorted(cuts.get(i, {}).items())
        at = 0
        for k in range(len(line.geo) - 1):
            a, b = line.geo[k], line.geo[k + 1]
            while at < len(marks) and marks[at][0][0] == k:
                (_, t), met = marks[at]
                at += 1
                first, last = k == 0 and t == 0.0, k == len(line.geo) - 2 and t == 1.0
                if first or last:
                    here = ends[i, 1 if last else 0]
                else:
                    p = between(a, b, t)
                    here = node(p)
                    if points[-1] != p:
                        points.append(p)
                    if len(points) > 1:
                        links.append((i, previous, here, points))
                        previous, points = here, [p]
                    else:
                        union.join(previous, here)
                for m, e, kind in met:
                    union.join(here, ends[m, e])
                    kinds[here].add(kind)
            if points[-1] != b:
                points.append(b)
        if len(points) > 1:
            links.append((i, previous, ends[i, 1], points))
        else:
            union.join(previous, ends[i, 1])

    number, nodes, merged = {}, [], defaultdict(set)
    for n in range(len(place)):
        merged[union.find(n)] |= kinds[n]
    order = ("exchange", "near", "touching", "shared")

    def final(n):
        root = union.find(n)
        if root not in number:
            number[root] = len(nodes)
            nodes.append((*place[root], next((k for k in order if k in merged[root]), "end")))
        return number[root]

    links = [(i, final(a), final(b), points) for i, a, b, points in links]
    chance = control(lines, grid, loose)
    return nodes, links, {"loose": len(loose), "joins": dict(Counter(h[0] for h in found)), "by_chance": dict(Counter(h[0] for h in chance)), "bands": by_band(found, chance)}


def halfway(points):
    """The point halfway along a line of (lon, lat)."""
    steps = [(p, q, math.dist(p[:2], q[:2])) for p, q in zip(points, points[1:])]
    left = sum(d for *_, d in steps) / 2
    for p, q, d in steps:
        if d and left <= d:
            return [p[k] + (q[k] - p[k]) * left / d for k in (0, 1)]
        left -= d
    return list(points[-1][:2])


def length(points):
    return sum(miles(a, b) for a, b in zip(points, points[1:]))


STEP, SLIVER = 3, 5  # miles


def at_borders(nodes, links, states):
    """Cuts each link where it goes from one state into another, so that each piece can have the pipe reported there. A
    stretch shorter than SLIVER doesn't count: many borders are rivers, and a line along one wanders across. A line with no
    longer stretch is in the state at its middle.

    Returns the nodes with the cuts added, the pieces, the link each piece is from and the state it is in.
    """
    walks = []  # each link's own points, and between them one every STEP: (lon, lat, is its own)
    for *_, points in links:
        walk = [(*points[0][:2], True)]
        for p, q in zip(points, points[1:]):
            n = max(1, math.ceil(miles(p, q) / STEP))
            walk += [(p[0] + (q[0] - p[0]) * j / n, p[1] + (q[1] - p[1]) * j / n, j == n) for j in range(1, n + 1)]
        walks.append(walk)
    found = iter(states.of([p[:2] for walk in walks for p in walk]))
    nodes, pieces, whole, where = list(nodes), [], [], []
    for i, (walk, (line, a, b, points)) in enumerate(zip(walks, links)):
        runs = []  # [state, first point, last point]
        for j, s in enumerate(str(next(found)) for _ in walk):
            if runs and runs[-1][0] == s:
                runs[-1][2] = j
            else:
                runs.append([s, j, j])
        kept = [r for r in runs if length(walk[r[1] : r[2] + 1]) >= SLIVER] or [next(r for r in runs if r[2] >= len(walk) // 2)]
        kept = [r for n, r in enumerate(kept) if not n or kept[n - 1][0] != r[0]]
        start, piece = a, [points[0]]
        at = 0
        for n, (s, *_) in enumerate(kept):
            if n + 1 < len(kept):
                end = kept[n + 1][1]
                border = (*walk[end][:2], "border")
                nodes.append(border)
                piece += [p[:2] for p in walk[at + 1 : end] if p[2]] + [border[:2]]
                pieces.append((line, start, len(nodes) - 1, piece))
                start, piece, at = len(nodes) - 1, [border[:2]], end
            else:
                piece += [p[:2] for p in walk[at + 1 :] if p[2]]
                pieces.append((line, start, b, piece))
            whole.append(i)
            where.append(s)
    return nodes, pieces, whole, where


def shared(miles_long, whole, pieces):
    """The miles of each piece, which add up to those of the link it's from. A cut lies a little off the great circle, so the
    pieces measured one by one would come to slightly more."""
    each = np.array([length(p) for *_, p in pieces])
    return each * (miles_long / np.bincount(whole, each, len(miles_long)))[whole]


def components(count, links):
    """Miles in each connected piece, largest first, and each node's piece."""
    union = Union()
    for _ in range(count):
        union.add()
    for _, a, b, _ in links:
        union.join(a, b)
    total = defaultdict(float)
    for _, a, _, points in links:
        total[union.find(a)] += length(points)
    return sorted(total.items(), key=lambda kv: -kv[1]), [union.find(n) for n in range(count)]
