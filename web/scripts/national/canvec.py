"""Canada's gas lines as one network, from Natural Resources Canada's topographic maps (CanVec, Open Government Licence - Canada).

The maps are drawn sheet by sheet, at 1:50,000 and again at 1:250,000. A line stops at the edge of one sheet and goes on in the next a few
metres or a few kilometres away, and some sheets leave a stretch out. So this joins them, and says how each join was made:

  touching   an end lies within TOUCH metres of another line
  ahead      an end that touches nothing goes on to the nearest line of another piece, up to AHEAD metres off, in the way it points
  facing     two loose ends point at each other, up to FACING metres apart
  nearest    a piece of over WHOLE km that is still by itself meets the nearest other, up to FACING metres off

All but the first lay a straight line over the gap, and `scale` says "gap" for it. Only a line that the maps say carries natural gas is
taken, or one whose product they don't give, where it goes on from a gas line at both of its ends. Stretches that only the coarser maps
have are added.

Some sheets give a gas line another product: between Kenora and Vermilion Bay, where no oil line has ever run, they call the Canadian
Mainline oil. So `walks` goes from station to station of the great systems over the lines of every product, and what it crosses is added.
"""
import math
import struct
import sys
import zipfile
from collections import Counter, defaultdict
from types import SimpleNamespace

import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components, dijkstra
from scipy.spatial import cKDTree

from network import MILE, albers, length, lonlat

TOUCH, AHEAD, FACING, WHOLE = 150.0, 3000.0, 16000.0, 50.0
STEP = 100.0  # metres between the points that are looked for near an end
ELSE = 400.0  # a line of no given product goes on from a gas line within this
NEW = 1200.0  # the coarser maps' lines are new where no finer one is within this
LAP = 1000.0  # and are taken with so much of an overlap at each end
OTHER, BARE = 1.1, 3.0  # what a kilometre of walking counts for on a line of another product than gas, and where nothing is drawn
JUMP = 14000.0  # metres: how far a walk may go over a gap between two sheets
ALONG = 300.0  # metres: lines nearer than this to each other are one
ROUND = 20000.0  # metres: a break in a great line is closed unless there is a way round it shorter than this
BESIDE, NIGH = 3000.0, 10000.0  # metres: a station is on the line of any product that it stands this near to, or else on a gas line this near
NORTH = 60.3  # past the last gas line that is joined to the rest: the one pipeline north of it moves oil, though one sheet says gas


def layer(path, name):
    """Every line of one layer of a zipped shapefile: [(its attributes, its parts as (lon, lat) lists)]."""
    with zipfile.ZipFile(path) as z:
        stem = next((n[:-4] for n in z.namelist() if n.endswith(f"/{name}.dbf")), None)
        if not stem:
            return []
        return shapes(z.read(stem + ".shp"), z.read(stem + ".dbf"))


def shapes(shp, dbf):
    """A shapefile's rows: [(attributes, parts as (lon, lat) lists)]. Lines and outlines, not points."""
    count, head, size = struct.unpack("<IHH", dbf[4:12])
    fields, at = [], 32
    while dbf[at] != 13:
        fields.append((dbf[at : at + 11].split(b"\0")[0].decode(), dbf[at + 16]))
        at += 32
    rows = []
    for i in range(count):
        o, row = head + i * size + 1, {}
        for f, w in fields:
            row[f] = dbf[o : o + w].decode("utf-8", "replace").strip("\0 ")
            o += w
        rows.append(row)
    lines, at = [], 100
    while at < len(shp):
        words = struct.unpack(">i", shp[at + 4 : at + 8])[0]
        body = shp[at + 8 : at + 8 + words * 2]
        at += 8 + words * 2
        if struct.unpack("<i", body[:4])[0] not in (3, 5, 13, 15, 23, 25):
            lines.append([])
            continue
        parts, points = struct.unpack("<ii", body[36:44])
        starts = [*struct.unpack(f"<{parts}i", body[44 : 44 + 4 * parts]), points]
        xy = struct.unpack(f"<{points * 2}d", body[44 + 4 * parts : 44 + 4 * parts + 16 * points])
        lines.append([[(xy[2 * k], xy[2 * k + 1]) for k in range(a, b)] for a, b in zip(starts, starts[1:])])
    if len(lines) != len(rows):
        raise ValueError(f"{len(lines)} shapes and {len(rows)} rows")
    return list(zip(rows, lines))


def dense(points, step=STEP):
    """A line on the map with a point at least every `step` metres, its own points among them."""
    p = np.array([albers(*q[:2]) for q in points])
    out = [p[:1]]
    for a, b in zip(p, p[1:]):
        m = max(1, math.ceil(math.dist(a, b) / step))
        out.append(a + (b - a) * np.arange(1, m + 1)[:, None] / m)
    return np.concatenate(out)


def metres(points):
    return float(np.hypot(*np.diff(points, axis=0).T).sum())


def lines(folder, scale):
    """Every line of one of the two maps: [(product, points on the map, how many pipes, which map)]."""
    for row, parts in layer(f"{folder}/canvec_{scale}_CA_Res_MGT_shp.zip", "pipeline_1"):
        for p in parts:
            if len(p) > 1 and max(q[1] for q in p) < NORTH:
                yield row["pippdt_en"], dense(p), int(row["numpip"]) if row["numpip"].isdigit() else 0, scale


def unlike(some, have, far=NEW, lap=LAP):
    """The stretches of these lines that are over `far` metres from any of those, with an overlap at each end. Scraps are dropped, but no
    line that is far from them from end to end."""
    near, lap, out = cKDTree(np.concatenate([p for p, *_ in have])), round(lap / STEP), []
    for p, *rest in some:
        edge = np.flatnonzero(np.diff(np.r_[0, (near.query(p)[0] > far).astype(int), 0]))
        out += [(p[max(0, a - lap) : b + lap], *rest) for a, b in zip(edge[::2], edge[1::2]) if (b - a) * STEP > 2 * far or (far < ELSE and b - a == len(p))]
    return out


def drawn(every):
    """The gas lines among those of both maps: [(points on the map, how many pipes, which map)]."""
    gas = [l[1:] for l in every if l[0] == "Natural Gas"]
    fine = [l for l in gas if l[-1] == "50K"]
    ends = cKDTree(np.concatenate([p[[0, -1]] for p, *_ in fine]))
    fine += [l for what, *l in every if what in ("Multiuse", "Not Identified") and l[-1] == "50K" and (ends.query(l[0][[0, -1]])[0] < ELSE).all()]
    return fine + unlike([l for l in gas if l[-1] == "250K"], fine)


def walks(every, ways):
    """The way from each place to the next over all the lines drawn, and straight over the gaps between them: [(points on the map, counted
    length over the straight one)]. `ways` is [((lon, lat), (lon, lat), how many times the straight way it may be)]. Where it is longer no
    map draws it, and the straight line stands in, with None for how long. A place beside a line is taken to be on it."""
    fine = [l for l in every if l[-1] == "50K"]
    more = unlike([(p, what, pipes, scale) for what, p, pipes, scale in every if scale == "250K"], [l[1:] for l in fine])
    some = [(what, p) for what, p, *_ in fine] + [(what, p) for p, what, *_ in more]
    start = np.r_[0, np.cumsum([len(p) for _, p in some])]
    pts, of = np.concatenate([p for _, p in some]), np.repeat(np.arange(len(some)), np.diff(start))
    tree = cKDTree(pts)
    on = np.flatnonzero(of[1:] == of[:-1])
    dear = np.array([1.0 if what == "Natural Gas" else OTHER for what, _ in some])
    a, b, cost = [on], [on + 1], [np.hypot(*(pts[on + 1] - pts[on]).T) * dear[of[on]]]
    for t in np.r_[start[:-1], start[1:] - 1]:
        j = np.array(tree.query_ball_point(pts[t], JUMP))
        j = j[of[j] != of[t]]
        d = np.hypot(*(pts[j] - pts[t]).T)
        order = np.lexsort((d, of[j]))
        first = order[np.unique(of[j][order], return_index=True)[1]]
        a.append(np.full(len(first), t))
        b.append(j[first])
        cost.append(d[first] * BARE + 1)
    a, b, cost = map(np.concatenate, (a, b, cost))
    web = coo_matrix((cost, (a, b)), (len(pts),) * 2).tocsr()
    gas = np.flatnonzero(dear[of] == 1.0)
    main = cKDTree(pts[gas])

    def on(p):
        """The point of a line that a place is on, or none."""
        (d, k), (e, j) = main.query(p), tree.query(p)
        return int(gas[k]) if d < BESIDE or (d < NIGH and e >= BESIDE) else int(j) if e < BESIDE else None

    out = []
    for p, q, winding in ways:
        p, q = np.array(albers(*p)), np.array(albers(*q))
        i, j = on(p), on(q)
        p, q = p if i is None else pts[i], q if j is None else pts[j]
        straight = max(math.dist(p, q), STEP)
        most = winding * straight + 30 * STEP
        if i is None or j is None:
            out.append((np.array([p, q]), None))
            continue
        gone, came = dijkstra(web, directed=False, indices=i, return_predecessors=True, limit=most)
        if gone[j] > most:
            out.append((np.array([p, q]), None))
            continue
        path = [j]
        while path[-1] != i:
            path.append(came[path[-1]])
        out.append((pts[path[::-1]], float(gone[j]) / straight))
    return out


def heading(points, last):
    """Which way a line runs at one of its ends, over its last two kilometres."""
    p = points[::-1] if last else points
    v = p[0] - p[min(len(p) - 1, round(2000 / STEP))]
    return v / max(1e-9, np.hypot(*v))


def joins(lines):
    """Where the lines meet: [(line, point on it, other line, point on it, metres, how)]."""
    start = np.r_[0, np.cumsum([len(p) for p, *_ in lines])]
    pts, of = np.concatenate([p for p, *_ in lines]), np.repeat(np.arange(len(lines)), np.diff(start))
    tree, km = cKDTree(pts), np.array([metres(p) / 1000 for p, *_ in lines])
    tips = [int(t) for i in range(len(lines)) for t in (start[i], start[i + 1] - 1)]
    way = {t: heading(lines[of[t]][0], t != start[of[t]]) for t in tips}
    found = []

    def pieces():
        ends = of[np.array([f[:2] for f in found], int).reshape(-1, 2)]
        return connected_components(coo_matrix((np.ones(len(ends)), ends.T), (len(lines),) * 2), directed=False)

    def add(t, j, how):
        found.append((int(t), int(j), float(np.hypot(*(pts[j] - pts[t]))), how))

    loose = []
    for t in tips:
        best = {}
        for j in tree.query_ball_point(pts[t], TOUCH):
            d = np.hypot(*(pts[j] - pts[t]))
            if of[j] != of[t] and d < best.get(of[j], (np.inf,))[0]:
                best[of[j]] = d, j
        for _, j in best.values():
            add(t, j, "touching")
        if not best:
            loose.append(t)
    _, group = pieces()
    still = []
    for t in loose:
        some = [(float(np.hypot(*(pts[j] - pts[t]))), j) for j in tree.query_ball_point(pts[t], AHEAD) if group[of[j]] != group[of[t]]]
        some = [(d, j) for d, j in some if d < 2 * TOUCH or np.dot(pts[j] - pts[t], way[t]) > 0.5 * d]
        if some:
            add(t, min(some)[1], "ahead")
        else:
            still.append(t)
    _, group = pieces()
    heads, pairs = cKDTree(pts[still]), []
    for x, t in enumerate(still):
        for y in heads.query_ball_point(pts[t], FACING):
            u = still[y]
            v = pts[u] - pts[t]
            d = float(np.hypot(*v))
            if y > x and group[of[u]] != group[of[t]] and min(np.dot(way[t], v), np.dot(way[u], -v)) > 0.85 * d:
                pairs.append((d, t, u))
    used = set()
    for _, t, u in sorted(pairs):
        if t not in used and u not in used and group[of[t]] != group[of[u]]:
            add(t, u, "facing")
            used |= {t, u}
            group = np.where(group == group[of[u]], group[of[t]], group)
    # What is still by itself and is no scrap meets the nearest other such piece, the nearest two of all first.
    while True:
        count, group = pieces()
        size = np.bincount(group, km, minlength=count)
        best = (FACING, None, None)
        for g in np.flatnonzero((size > WHOLE) & (size < size.max())):
            mine, others = np.flatnonzero(group[of] == g), np.flatnonzero((size > WHOLE)[group[of]] & (group[of] != g))
            d, j = cKDTree(pts[others]).query(pts[mine])
            k = d.argmin()
            if d[k] < best[0]:
                best = d[k], mine[k], others[j[k]]
        if best[1] is None:
            break
        add(best[1], best[2], "nearest")
    return [(int(of[t]), int(t - start[of[t]]), int(of[j]), int(j - start[of[j]]), d, how) for t, j, d, how in found]


def mended(lines, found, walked):
    """The breaks in the `walked` lines that `joins` left open, in its terms. It sees no need to close one whose two sides hang together some other
    way, but a great line goes on where a map breaks off, and gas shouldn't have to go round by a town's own pipes."""
    start = np.r_[0, np.cumsum([len(p) for p, *_ in lines])]
    pts, of = np.concatenate([p for p, *_ in lines]), np.repeat(np.arange(len(lines)), np.diff(start))
    tree, out = cKDTree(pts), []
    step = np.flatnonzero(of[1:] == of[:-1])
    a, b = np.r_[step, [start[i] + p for i, p, *_ in found]].astype(int), np.r_[step + 1, [start[j] + q for _, _, j, q, *_ in found]].astype(int)
    web = coo_matrix((np.maximum(np.hypot(*(pts[a] - pts[b]).T), 1e-3), (a, b)), (len(pts),) * 2).tocsr()
    for way in walked:
        d, on = tree.query(dense([lonlat(*q) for q in way]))
        on = on[d < ALONG]
        for p, q in {(int(p), int(q)) for p, q in zip(on, on[1:]) if of[p] != of[q]}:
            if dijkstra(web, directed=False, indices=p, limit=ROUND)[q] == np.inf:
                out.append((int(of[p]), int(p - start[of[p]]), int(of[q]), int(q - start[of[q]]), float(np.hypot(*(pts[p] - pts[q]))), "mended"))
    return out


def network(every, walked=(), apart=()):
    """The largest piece of all that joins up: places, and links between them as (line, a, b, points). `scale` says which map drew a link, or
    "gap" where none did, `pipes` how many pipes the maps say it has (0 where they don't), and `left` the kilometres of each piece that stays
    outside, with a place on it. Of the `walked` lines, those stretches are added that no gas line runs along, and what runs along those of `apart` is left out."""
    thick = lambda ways: [(dense([lonlat(*q) for q in p]), 0, "other") for p in ways]
    lines = drawn(every)
    lines = unlike(lines, thick(apart), ALONG, 0.0) if len(apart) else lines
    lines += unlike(thick(walked), lines, ALONG, ALONG)
    found = joins(lines)
    found += mended(lines, found, walked)
    cuts = defaultdict(set)
    for i, p, j, q, *_ in found:
        cuts[i].add(p)
        cuts[j].add(q)
    cuts = [sorted(cuts[i] | {0, len(p) - 1}) for i, (p, *_) in enumerate(lines)]
    number, xy = {}, []
    for i, (p, *_) in enumerate(lines):
        for c in cuts[i]:
            number[i, c] = len(xy)
            xy.append(p[c])

    def pieces(pairs, count):
        pairs = np.array(pairs, int).reshape(-1, 2)
        return connected_components(coo_matrix((np.ones(len(pairs)), pairs.T), (count, count)), directed=False)

    # Ends that touch are one place.
    _, place = pieces([(number[i, p], number[j, q]) for i, p, j, q, _, how in found if how == "touching"], len(xy))
    spot = np.array([np.bincount(place, [v[c] for v in xy]) for c in (0, 1)]).T / np.bincount(place)[:, None]
    links = [(place[number[i, c]], place[number[i, d]], p[c : d + 1], pipes, scale) for i, (p, pipes, scale) in enumerate(lines) for c, d in zip(cuts[i], cuts[i][1:])]
    for i, p, j, q, _, how in found:
        if how != "touching":
            a, b = place[number[i, p]], place[number[j, q]]
            links.append((a, b, spot[[a, b]], 0, "gap"))
    links = [l for l in links if l[0] != l[1]]
    count, piece = pieces([l[:2] for l in links], len(spot))
    size = np.bincount(piece[[l[0] for l in links]], [metres(l[2]) / 1000 for l in links], minlength=count)
    main = size.argmax()
    kept = piece == main
    new = np.cumsum(kept) - 1
    links = [l for l in links if kept[l[0]]]
    return SimpleNamespace(
        nodes=[lonlat(*s) for s in spot[kept]],
        links=[(i, int(new[a]), int(new[b]), [lonlat(*q) for q in (spot[a], *points[1:-1], spot[b])]) for i, (a, b, points, *_) in enumerate(links)],
        pipes=np.array([l[3] for l in links]),
        scale=np.array([l[4] for l in links]),
        joins=Counter(f[-1] for f in found),
        left=sorted(((float(size[g]), *lonlat(*spot[np.flatnonzero(piece == g)[0]])) for g in np.flatnonzero(size > 1) if g != main), reverse=True),
    )


if __name__ == "__main__":
    n = network([*lines(sys.argv[1], "50K"), *lines(sys.argv[1], "250K")])
    long = np.array([length(points) for *_, points in n.links]) * MILE / 1000
    print(f"{len(n.nodes)} places, {len(n.links)} links, {long.sum():,.0f} km:", {str(s): round(long[n.scale == s].sum()) for s in np.unique(n.scale)}, dict(n.joins))
    print("pipes", {int(p): round(long[n.pipes == p].sum()) for p in np.unique(n.pipes)})
    print(f"left out: {len(n.left)} pieces, {sum(l[0] for l in n.left):,.0f} km; the largest", [(round(k), round(y, 2), round(x, 2)) for k, x, y in n.left[:14]])
    gaps = sorted(((long[i], n.links[i][3][0]) for i in np.flatnonzero(n.scale == "gap")), reverse=True)
    print("longest gaps", [(round(g, 1), round(p[1], 2), round(p[0], 2)) for g, p in gaps[:20]])
