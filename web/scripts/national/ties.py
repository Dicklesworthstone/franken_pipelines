"""Where the flow model lets gas pass between lines that the map does not join. Every one of these is an assumption.

The map draws no interconnections. Real ones stand mostly where one company's line crosses or meets another's, so the
model takes five kinds, and the page draws none of them as pipe:

  gap        two ends of one company's line stop within OWN of each other: the drawing breaks off and starts again.
             Measured on the gas map: 1,049 such gaps, against 211 when each piece is moved 30 to 60 miles at random
  border     EIA's capacity table has a pipeline crossing a state line where the map breaks it, up to LOST apart
  crossing   two lines cross with no join there
  hand-over  a line stops within HAND of another company's line, as where one pipeline delivers into the next
  reach      a piece of network still cut off from the rest is tied to the nearest line of another piece, up to FAR away

`network.py` never uses these. What is drawn and measured as connected stays apart from what the model supposes.
"""
import math
from collections import defaultdict

import numpy as np
from scipy.spatial import cKDTree

from network import CELL, MILE, Union, albers

FAR = 25 * MILE
HAND = 2 * MILE
OWN = 2 * MILE
LOST = 60 * MILE


def cut(nodes, links, at):
    """Cuts links at given places. `at` is {link: [(segment, share along it, tag)]}; returns {tag: node}. A place at a
    link's own end is that end's node, and two places at one point share a node."""
    where = {}
    for i, marks in at.items():
        line, a, b, points = links[i]
        node, start, done = a, [points[0]], 0  # the piece being drawn, and how many segments of the link it has passed
        for k, t, tag in sorted(marks):
            p, q = points[k], points[k + 1]
            here = p if t == 0 else q if t == 1 else (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
            if t == 1 and k == len(points) - 2:
                where[tag] = b
                continue
            for v in [*points[done + 1 : k + 1], here]:
                if v != start[-1]:
                    start.append(v)
            done = max(done, k)
            if len(start) > 1:
                nodes.append((*here, "crossing"))
                links.append((line, node, len(nodes) - 1, start))
                node, start = len(nodes) - 1, [here]
            where[tag] = node
        links[i] = (line, node, b, start + [v for v in points[done + 1 :] if v != start[-1] or v == points[-1]])
    return where


def crossings(nodes, links):
    """Cuts every pair of lines that cross with no node in common, and returns the ties made: [(node, node)]."""
    count = np.array([len(points) - 1 for *_, points in links])
    owner = np.repeat(np.arange(len(links)), count)
    first = np.cumsum(count) - count
    a = np.array([albers(*p) for *_, points in links for p in points[:-1]])
    b = np.array([albers(*p) for *_, points in links for p in points[1:]])
    ends = np.array([(m, n) for _, m, n, _ in links])
    # List each segment under every CELL-sized square it passes through, then pair up the segments of each square.
    steps = (np.hypot(*(b - a).T) / (CELL / 2)).astype(int) + 1
    seg = np.repeat(np.arange(len(a)), steps + 1)
    share = (np.arange(len(seg)) - np.repeat(np.cumsum(steps + 1) - steps - 1, steps + 1)) / steps[seg]
    square = np.floor((a[seg] + (b - a)[seg] * share[:, None]) / CELL).astype(np.int64)
    listed = np.unique(np.stack([(square[:, 0] + 2**20) * 2**21 + square[:, 1] + 2**20, seg], 1), axis=0)
    left, right, start = [], [], np.flatnonzero(np.r_[True, listed[1:, 0] != listed[:-1, 0]])
    size = np.diff(np.r_[start, len(listed)])
    for n in np.unique(size[size > 1]):
        i, j = np.triu_indices(n, 1)
        group = listed[start[size == n][:, None] + np.arange(n), 1]
        left.append(group[:, i].ravel())
        right.append(group[:, j].ravel())
    p, q = np.concatenate(left), np.concatenate(right)
    p, q = np.unique(np.stack([np.minimum(p, q), np.maximum(p, q)], 1), axis=0).T
    i, j = owner[p], owner[q]
    apart = (i != j) & (ends[i, 0] != ends[j, 0]) & (ends[i, 0] != ends[j, 1]) & (ends[i, 1] != ends[j, 0]) & (ends[i, 1] != ends[j, 1])
    p, q = p[apart], q[apart]
    r, s, w = (b - a)[p], (b - a)[q], a[q] - a[p]
    cross = lambda u, v: u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
    den = cross(r, s)
    with np.errstate(divide="ignore", invalid="ignore"):
        t, u = cross(w, s) / den, cross(w, r) / den
    hit = np.flatnonzero((den != 0) & (t >= 0) & (t <= 1) & (u >= 0) & (u <= 1))
    found, at = {}, defaultdict(list)
    for h in hit:
        found.setdefault((int(owner[p[h]]), int(owner[q[h]])), h)
    for tag, h in found.items():
        for side, (e, x) in enumerate(((p[h], t[h]), (q[h], u[h]))):
            at[int(owner[e])].append((int(e - first[owner[e]]), float(x), (tag, side)))
    where = cut(nodes, links, at)
    return [(where[tag, 0], where[tag, 1]) for tag in found]


def gaps(nodes, links, owner, state, crossed):
    """Ties a company's own pieces across breaks in the drawing. `crossed` lists (company, state, state) for the borders
    its line is reported to cross. Returns [(node, node, metres, kind)], nearest first."""
    mine, made = defaultdict(list), []
    for i, name in enumerate(owner):
        if name:
            mine[name].append(i)
    borders = defaultdict(set)
    for name, s, t in crossed:
        borders[name].add((min(s, t), max(s, t)))
    for name, own in mine.items():
        union, degree = {}, defaultdict(int)

        def find(n):
            while union.setdefault(n, n) != n:
                union[n] = n = union[union[n]]
            return n

        across = set()
        for i in own:
            _, a, b, _ = links[i]
            union[find(a)] = find(b)
            degree[a] += 1
            degree[b] += 1
            across.add((min(state[a], state[b]), max(state[a], state[b])))
        ends = [n for n, d in degree.items() if d == 1]
        if len(ends) < 2 or len({find(n) for n in ends}) < 2:
            continue
        where = np.array([albers(*nodes[n][:2]) for n in ends])
        near = sorted((math.dist(where[i], where[j]), i, j) for i, j in cKDTree(where).query_pairs(OWN))
        far = []
        for s, t in borders[name] - across:
            left, right = [k for k, n in enumerate(ends) if state[n] == s], [k for k, n in enumerate(ends) if state[n] == t]
            if left and right:
                d, j = cKDTree(where[right]).query(where[left])
                k = int(np.argmin(d))
                if d[k] <= LOST:
                    far.append((float(d[k]), left[k], right[int(j[k])]))
        for kind, found in (("gap", near), ("border", sorted(far))):
            for d, i, j in found:
                if find(ends[i]) != find(ends[j]):
                    union[find(ends[i])] = find(ends[j])
                    made.append((ends[i], ends[j], d, kind))
    return made


def handovers(nodes, links, owner):
    """Ties each line end to the nearest line of another company within HAND. `owner` names each link's company.
    Returns [(node, node, metres)]."""
    degree = np.bincount([n for _, a, b, _ in links for n in (a, b)], minlength=len(nodes))
    near = np.array([(m if k <= len(points) // 2 else n, i) for i, (_, m, n, points) in enumerate(links) for k in range(len(points))])
    tree = cKDTree(np.array([albers(*p) for *_, points in links for p in points]))
    made = []
    for i, (_, a, b, _) in enumerate(links):
        for n in (a, b):
            if degree[n] != 1:
                continue
            hits = sorted(tree.query_ball_point(albers(*nodes[n][:2]), HAND), key=lambda e: math.dist(tree.data[e], albers(*nodes[n][:2])))
            e = next((e for e in hits if owner[near[e][1]] != owner[i]), None)
            if e is not None:
                made.append((n, int(near[e][0]), math.dist(tree.data[e], albers(*nodes[n][:2]))))
    return made


def reach(nodes, links, ties):
    """Ties each cut-off piece to the nearest line of another piece, smallest first. Returns [(node, node, metres)]."""
    union = Union()
    for _ in nodes:
        union.add()
    for m, n in [(m, n) for _, m, n, _ in links] + [t[:2] for t in ties]:
        union.join(m, n)
    # Vertices are close enough together here (a few hundred metres) to stand for the line between them. A tie goes to the
    # nearer end of the line it finds, so that no line has to be cut again.
    near = np.array([m if k <= len(points) // 2 else n for _, m, n, points in links for k in range(len(points))])
    tree = cKDTree(np.array([albers(*p) for *_, points in links for p in points]))
    member = defaultdict(list)
    for n in range(len(nodes)):
        member[union.find(n)].append(n)
    made = []
    for root in sorted(member, key=lambda r: len(member[r]))[:-1]:
        spots, best = np.array([albers(*nodes[n][:2]) for n in member[root]]), None
        k = 32
        while best is None and k <= 8192:
            far, hits = tree.query(spots, k=min(k, len(near)), distance_upper_bound=FAR)
            for d, e, n in sorted((d, e, n) for ds, es, n in zip(far.tolist(), hits.tolist(), member[root]) for d, e in zip(ds, es) if d < FAR):
                if union.find(int(near[e])) != union.find(n):
                    best = (n, int(near[e]), d)
                    break
            if not np.isfinite(far[:, -1]).any():
                break
            k *= 4
        if best:
            made.append(best)
            union.join(*best[:2])
    return made
