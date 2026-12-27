"""Where the flow model lets gas pass between lines that the map does not join. Every one of these is an assumption.

The map draws no interconnections. Real ones stand mostly where one company's line crosses or meets another's, so the
model takes six kinds, and the page draws none of them as pipe:

  gap        two ends of one company's line stop within OWN of each other: the drawing breaks off and starts again.
             Measured on the gas map: 1,049 such gaps, against 211 when each piece is moved 30 to 60 miles at random
  border     EIA's capacity table has a pipeline crossing a state line where the map breaks it, up to LOST apart
  crossing   two lines cross with no join there
  ending     a line stops within HAND of another company's line, or of one of its own company's that none of its lines join it to. There
             are 1,201 and 860 such ends, against 626 and 129 when each is moved 30 to 60 miles at random
  meeting    a line that EIA never drew, or stops short, is known to meet another company's, which EIA drew some way off
  reach      a piece of network still cut off from the rest is tied to the nearest line of another piece, up to FAR away

`network.py` never uses these. What is drawn and measured as connected stays apart from what the model supposes.
"""
import math
from collections import defaultdict

import numpy as np
from scipy.spatial import cKDTree

from names import key
from network import CELL, MILE, Union, albers, between, nearest

FAR = 25 * MILE
OWN = 2 * MILE
HAND = 250  # metres
# Where a line that EIA's drawing stops short is known to end: (its end on the map, whose it is, whose line it joins, how far off that is).
ENDS = [
    # Transco's Station 85 near Butler, Alabama, by Kinder Morgan's own overview of the line.
    ((-88.292, 32.107), "MIDCONTINENT EXPRESS", "TRANSCONTINENTAL", 6 * MILE),
]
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
            here = p if t == 0 else q if t == 1 else between(p, q, t)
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


def endings(nodes, links, owner):
    """Ties each line that stops just short of another line to the nearest point of it. Returns [(node, node)]."""
    on = defaultdict(list)
    for i, (_, a, b, _) in enumerate(links):
        on[a].append(i)
        on[b].append(i)
    # The links a line's end belongs with already: its own, those that one joins at its other end, and all that its company's lines lead to.
    kin = {n: {j for m in links[i][1:3] for j in on[m]} for n, (i, *more) in on.items() if not more and owner[i]}
    piece = Union()
    for _ in links:
        piece.add()
    for several in on.values():
        first = {}
        for i in several:
            piece.join(i, first.setdefault(owner[i], i))
    joined = lambda n, i: i in kin[n] or piece.find(i) == piece.find(on[n][0])
    ends = list(kin)
    segments = [(i, k, albers(*p), albers(*q)) for i, (*_, points) in enumerate(links) if owner[i] for k, (p, q) in enumerate(zip(points, points[1:]))]
    if not ends or not segments:
        return []
    # A point at least every HAND along every line finds the segments that could be near enough.
    spots, of = [], []
    for s, (_, _, p, q) in enumerate(segments):
        for t in range(steps := int(math.dist(p, q) / HAND) + 1):
            spots.append((p[0] + (q[0] - p[0]) * (t + 0.5) / steps, p[1] + (q[1] - p[1]) * (t + 0.5) / steps))
            of.append(s)
    where = [albers(*nodes[n][:2]) for n in ends]
    at, tied = defaultdict(list), []
    for n, p, close in zip(ends, where, cKDTree(np.array(spots)).query_ball_point(np.array(where), 1.5 * HAND)):
        found = [(*nearest(p, *segments[s][2:]), *segments[s][:2]) for s in sorted({of[c] for c in close}) if not joined(n, segments[s][0])]
        if found and (best := min(found))[0] <= HAND:
            at[best[2]].append((best[3], best[1], n))
            tied.append(n)
    node = cut(nodes, links, at)
    return [(n, node[n]) for n in tied if node[n] != n]


def ends(nodes, links, owner, known=ENDS):
    """The ends of lines that EIA stops short, as `meetings` takes them: [(the end, the company whose line it joins, how far off that may be)]."""
    degree, whose = defaultdict(int), {}
    for (_, a, b, _), name in zip(links, owner):
        for n in (a, b):
            degree[n] += 1
            whose[n] = name
    out = []
    for place, company, other, off in known:
        p = albers(*place)
        far, n = min((math.dist(p, albers(*nodes[n][:2])), n) for n, d in degree.items() if d == 1 and whose[n] == company)
        if far > MILE:
            raise ValueError(f"no line of {company} ends at {place}")
        out.append((nodes[n][:2], other, off))
    return out


def meetings(nodes, links, lines, places):
    """Ties lines to those they are known to meet: lines that EIA never drew, as `network.meetings` lists them, and lines that it stops
    short, as `ends` does. Where a company has several lines in reach they meet at a station, so each is tied. Returns [(node, node)]."""
    at, here = defaultdict(list), {n[:2]: k for k, n in enumerate(nodes)}
    for n, (place, company, within) in enumerate(places):
        p = albers(*place)
        for i, (line, _, _, points) in enumerate(links):
            if company in (lines[line].operator, key(lines[line].operator)):
                xy = [albers(*q) for q in points]
                far, share, k = min((*nearest(p, a, b), k) for k, (a, b) in enumerate(zip(xy, xy[1:])))
                if far <= within:
                    at[i].append((k, share, (n, i)))
    if missing := set(range(len(places))) - {tag[0] for marks in at.values() for *_, tag in marks}:
        raise ValueError(f"no line of {[places[n][1] for n in missing]} where one is met")
    return [(here[places[n][0]], node) for (n, _), node in cut(nodes, links, at).items()]


def uncut(nodes, links, there, tied):
    """Which links make up each piece of line in a year when some lines weren't there yet: those of one line follow one another again where
    only a line that wasn't there had cut it. `there` says which links were, and `tied` which nodes are still tied to others."""
    free = {links[i][1]: int(i) for i in np.flatnonzero(there) if nodes[links[i][1]][2] == "crossing" and links[i][1] not in tied}
    made = []
    for i in np.flatnonzero(there):
        if links[i][1] not in free:
            parts = [int(i)]
            while links[parts[-1]][2] in free:
                parts.append(free[links[parts[-1]][2]])
            made.append(parts)
    return sorted(made, key=min)  # in the order they would be in uncut, since `cut` leaves a link's last piece in its place


def healed(parts, lines):
    """Pieces of a line that follow one another as one link, without the corners that only the cuts had put in it."""
    line, a, _, points = parts[0]
    points = list(points)
    for _, _, _, more in parts[1:]:
        if points[-1] not in lines[line].geo:
            points.pop()
        points += more[1:]
    return line, a, parts[-1][2], points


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
