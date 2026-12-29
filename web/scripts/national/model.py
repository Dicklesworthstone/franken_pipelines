"""Puts a year of gas on the joined network: where it enters, where it leaves, and how big each pipe probably is.

EIA reports production, use and border trade by state or by crossing, never by place on a line. So this places them:

  production     on the gatherers' compressor stations of the state, by horsepower. Where it has none, on the ends of its
                 branch lines, evenly over the state or over each of its districts where EIA gives the gas by district
  offshore gas   on the outer ends of the lines in federal waters
  power plants   on the line nearest each plant, by the gas each burned
  storage        on the line nearest each underground store, by the gas each gave back and took in over the year
  other use      on the ends of the branch lines of the state, evenly
  border trade   on the line nearest each crossing or terminal

PHMSA reports each operator's miles of pipe by diameter in each state, not which line has which. `lanes` and `diameters` give
the operator's largest pipe in a state to its busiest line there, down to its smallest pipe on its quietest. `diameters` keeps
the miles of each size that it reports there, and so does `lanes`, but for pipe too thin to lie where it would come.

The flow is the one that carries the gas for the least work against friction, which is what the pressure equations of an
unthrottled network also give. The state-to-state flows EIA reports are what the result is held to, and only `fit.py` hands
`flows` any of them.
"""
from collections import Counter, defaultdict
from itertools import combinations

import numpy as np
from scipy.linalg import cho_factor, cho_solve
from scipy.sparse import coo_matrix, csc_matrix, csr_matrix, vstack
from scipy.sparse.csgraph import breadth_first_order, connected_components, maximum_flow
from scipy.sparse.linalg import LinearOperator, cg, splu
from scipy.spatial import cKDTree

from network import MILE, Union, albers

M3S = 28316.846592 / (365 * 86400)  # a million cubic feet a year, in cubic metres a second at standard conditions
INCH = 0.0254
# Pipeline gas at about 60 °F: density at standard conditions (kg/m³), Z·R·T/M in the line (m²/s²), and a commercial
# pipe's roughness (m). The browser's solver works friction out from the flow; the build uses the fully rough limit.
RHO, ZRT, ROUGH = 0.72, 0.88 * 8.314462618 / 0.0174 * 288.7, 1.8e-5
NEAR = 20 * MILE


def bore(inches):
    """Inside diameter in metres for a nominal pipe size, taking a wall of 1.25% of the outside diameter on each side."""
    outside = np.where(np.asarray(inches) < 14, np.asarray(inches) + 0.6, inches) * INCH
    return outside * 0.975


# Miles. A drawn link of no length still has to have some resistance and hold some gas.
SHORTEST = 0.01
# What gas loses at the end of a line that meets others, as lengths of its own bore: a tee taken by its branch, an open gate valve and a
# bend, by the usual tables of fittings. Without it the shortest pieces at a hub have almost no resistance: any difference in pressure
# drives gas round them, and the browser's solver goes round with it (246 rounds for a step at rest at Waha, and not 2).
JOINT = 60 + 8 + 30


def resistance(miles_long, inches, strands, joints=0):
    """K in p1² - p2² = K q|q|, with pressure in pascals and q in standard cubic metres a second. `joints` is how many of the line's two
    ends meet other lines."""
    return drag(bore(inches), miles_long, strands, joints)


def drag(d, miles_long, strands, joints=0):
    """The same for pipe of a given bore in metres."""
    long = np.maximum(miles_long, SHORTEST) * MILE + JOINT * d * joints
    f = (-1.8 * np.log10((ROUGH / d / 3.7) ** 1.11)) ** -2
    return 16 * f * ZRT * RHO**2 * long / (np.pi**2 * d**5) / np.asarray(strands, float) ** 2


def merged(count, ties):
    """One number for every group of nodes tied together."""
    union = Union()
    for _ in range(count):
        union.add()
    for t in ties:
        union.join(t[0], t[1])
    number = {}
    return np.array([number.setdefault(union.find(n), len(number)) for n in range(count)])


def richness(state, district, ends, made, wide=None):
    """How much of its state's field gas each place takes, next to the others there: the part its district made, shared over the line
    ends the district has by how `wide` they are. `made` is {state: {district: part of the state's gas}}."""
    wide, many = np.ones(len(state)) if wide is None else wide, Counter()
    for n in ends:
        many[state[n], district[n]] += wide[n]
    out = np.zeros(len(state))
    for n in ends:
        parts = made.get(state[n])
        out[n] = parts.get(district[n], 0) * wide[n] / many[state[n], district[n]] if parts else wide[n]
    return out


def outlets(count, a, b, state, ends, inches, strands, factor):
    """What the listed pipes at each place let through. Returns how wide each line end is next to the others in its state, by what its
    pipe carries, with an end of no listed size taken as an average one, and the most gas that any place can take or give, in
    million cubic feet a day: no bound where a line without a listed size (0 inches) comes to it."""
    most, listed = np.zeros(count), inches > 0
    each = np.full(len(a), np.inf)
    each[listed] = np.sqrt(CLOSEST / RATED) * capacity(inches[listed], strands[listed]) * factor[listed]
    for end in (a, b):
        np.maximum.at(most, end, each)
    wide = np.ones(count)
    for s in np.unique(np.asarray(state)[ends]):
        mine = ends[np.asarray(state)[ends] == s]
        known = mine[np.isfinite(most[mine]) & (most[mine] > 0)]
        if len(known):
            wide[known] = most[known] / most[known].mean()
    return wide, most


def nearest(tree, at, gas, most, within):
    """The place nearest to a point whose pipes can take or give so much gas, and how far off it is. Where none within reach can, the
    nearest of all."""
    far, places = tree.query(at, k=min(200, tree.n))
    far, places = np.atleast_1d(far), np.atleast_1d(places)
    can = np.flatnonzero((far < within) & (most[places] >= gas))
    k = can[0] if len(can) else 0
    return far[k], places[k]


def place(nodes, state, degree, onshore, gas, offshore, points, places, small, plants, stations, mapped, stores=(), days=365, own={}, rich=None, wide=None, most=None):
    """Net gas put in at each node (standard m³/s; below zero where it leaves), balanced over the whole network, and what
    each part came to. `onshore` marks nodes inside a state; `mapped` holds the operators that have a line on the map. The
    volumes are those of so many `days`. `own` lists the nodes on each operator's lines. `rich` is `richness`, or all ends alike.
    `wide` and `most` are from `outlets`: gas used all over a state leaves by its line ends in proportion to what they carry, and a plant, a
    store or a border crossing is on the nearest line that can carry its gas."""
    put = np.zeros(len(nodes))
    wide = np.ones(len(nodes)) if wide is None else wide
    most = np.full(len(nodes), np.inf) if most is None else most
    xy = np.array([albers(*n[:2]) for n in nodes])
    tree = cKDTree(xy)
    by_state = defaultdict(list)
    for n in np.flatnonzero((degree == 1) & onshore):
        by_state[state[n]].append(n)
    kinds = {"field": np.zeros(len(nodes)), "offshore": np.zeros(len(nodes)), "power": np.zeros(len(nodes)), "storage": np.zeros(len(nodes)), "other": np.zeros(len(nodes)), "border": np.zeros(len(nodes))}
    missed = defaultdict(float)
    field = defaultdict(list)
    typical = np.median([s["hp"] for s in stations if s["hp"]])
    for s in stations:
        # A company whose lines aren't on the map is a gatherer, unless it is an interstate pipeline that the map leaves out.
        if s["interstate"] or s["key"] in mapped or s["owner"] in mapped:
            continue
        d, n = tree.query(albers(*s["at"]))
        if d < NEAR and state[n]:
            field[state[n]].append((n, s["hp"] or typical))
    for code, a in gas.items():
        if code not in by_state:
            missed["production"] += a["production"]
            missed["use"] += a["consumption"]
            continue
        spots = field.get(code) or [(n, 1.0 if rich is None else rich[n]) for n in by_state[code]]
        total = sum(w for _, w in spots)
        for n, w in spots:
            kinds["field"][n] += a["production"] * w / total
        here = []
        burn = a["power"] / max(sum(p["mmcf"] for p in plants if p["state"] == code), 1e-9)
        for p in plants:
            if p["state"] == code:
                d, n = nearest(tree, albers(*p["at"]), p["mmcf"] * burn / days, most, NEAR)
                if d < NEAR:
                    here.append((n, p["mmcf"]))
        burned = sum(v for _, v in here)
        for n, v in here:
            kinds["power"][n] -= a["power"] * v / burned
        rest = a["consumption"] - (a["power"] if burned else 0)
        held = []
        for f in stores:
            if f["state"] == code:
                # A store fills and empties through its own company's line where one is in reach, and else through the nearest.
                at = albers(*f["at"])
                its = np.asarray(own.get(f["key"], ()), int)
                # It works about half the year each way.
                need = max(f["gave"], f["took"]) / 180
                d, n = nearest(tree, at, need, most, NEAR)
                its = its[most[its] >= need] if len(its) else its
                if len(its):
                    away = np.hypot(*(xy[its] - at).T)
                    if away.min() < NEAR:
                        d, n = away.min(), its[away.argmin()]
                if d < NEAR:
                    held.append((n, f))
        for way, sign in (("gave", 1), ("took", -1)):
            total = sum(f[way] for _, f in held)
            for n, f in held if total else ():
                kinds["storage"][n] += sign * a[way] * f[way] / total
            if not total:
                # With no store near a line, what storage gives the state is that much less brought in for its use.
                rest -= sign * a.get(way, 0)
        whole = sum(wide[n] for n in by_state[code])
        for n in by_state[code]:
            kinds["other"][n] -= rest * wide[n] / whole
    sea = np.flatnonzero((degree == 1) & ~onshore & (xy[:, 1] < albers(-90, 29.8)[1]) & (np.array([n[0] for n in nodes]) > -97.5) & (np.array([n[0] for n in nodes]) < -87))
    kinds["offshore"][sea] = offshore / len(sea)
    for (town, _, kind), v in points.items():
        if town not in places and v <= small:
            missed["border"] += v
            continue
        d, n = nearest(tree, albers(*places[town]), v / days, most, 2 * NEAR)
        if d < 2 * NEAR:
            kinds["border"][n] += v if kind == "pipe-in" else -v
        else:
            missed["border"] += v
    inflow = kinds["field"].sum() + kinds["offshore"].sum() + np.maximum(kinds["border"], 0).sum()
    out = -np.minimum(kinds["border"], 0).sum() - kinds["power"].sum()
    scale = (inflow - out + kinds["storage"].sum()) / -kinds["other"].sum()
    # What comes in less what goes out as reported, as a share of all that is used.
    off = sum(v.sum() for v in kinds.values()) / -(kinds["other"] + kinds["power"]).sum()
    kinds["other"] *= scale
    for v in kinds.values():
        put += v
    unit = M3S * 365 / days
    return put * unit, {k: v * unit for k, v in kinds.items()}, {"other use scaled by": scale, "off by": off, **missed}


def level(put, piece):
    """The same gas with every piece of the network in balance by itself. Where a piece is given more than it uses, or uses more
    than it is given, the larger side comes down to the smaller."""
    sides = [np.bincount(piece, np.maximum(way * put, 0)) for way in (1, -1)]
    least = np.minimum(*sides)
    into, out = (np.divide(least, side, out=np.zeros_like(side), where=side > 0) for side in sides)
    return put * np.where(put > 0, into[piece], out[piece])


def forced(count, a, b, loads):
    """The most that any of `loads` sends through each link that has no way round it, and 0 for every other link. All that is put
    in beyond such a link has to cross it, whatever the pipes are like."""
    ends, order = np.concatenate([a, b]), np.argsort(np.concatenate([a, b]), kind="stable")
    first = np.searchsorted(ends[order], np.arange(count + 1)).tolist()
    far, link = np.concatenate([b, a])[order].tolist(), (order % max(len(a), 1)).tolist()
    seen, low, came, back = [-1] * count, [0] * count, [-1] * count, [-1] * count
    visited, at = [], first[:count]
    for root in range(count):
        if seen[root] >= 0:
            continue
        seen[root] = low[root] = len(visited)
        visited.append(root)
        here = root
        while here >= 0:
            if at[here] < first[here + 1]:
                i = at[here]
                at[here] += 1
                there = far[i]
                if link[i] == came[here] or there == here:
                    continue
                if seen[there] < 0:
                    seen[there] = low[there] = len(visited)
                    visited.append(there)
                    came[there], back[there] = link[i], here
                    here = there
                else:
                    low[here] = min(low[here], seen[there])
            else:
                if back[here] >= 0:
                    low[back[here]] = min(low[back[here]], low[here])
                here = back[here]
    beyond, most = np.array(loads, float).T.copy(), np.zeros(len(a))
    for place in reversed(visited):
        if back[place] >= 0:
            beyond[back[place]] += beyond[place]
            if low[place] == seen[place]:
                most[came[place]] = np.abs(beyond[place]).max()
    return most


def squeezed(count, a, b, most, free, loads):
    """What each link has to be able to carry so that all the gas of every one of `loads` can get from where it goes in to where it
    comes out, whichever way it takes. Zero for a link that is wide enough already.

    A link that gas has no way round needs what `forced` says. A gas store joined to its company's lines at two places has no such
    link, and both of its pipes together can still be too small. Where some gas can't get through, the links it is held up at, which
    are as full as they can be, are widened by the same share, and by no more than lets it past.

    most  what each link can carry now, and `free` which of them may be widened
    """
    a, b, room, alone = np.asarray(a), np.asarray(b), np.array(most, float), forced(count, a, b, loads)
    need = np.where(free & (alone > room), alone, 0)
    # The rest is the same with every such link drawn together to a place, and far quicker to solve.
    together = lambda on: connected_components(csr_matrix((np.ones(on.sum()), (a[on], b[on])), shape=(count, count)), directed=False)[1]
    folded = together(alone > 0)
    a, b, loads, count = folded[a], folded[b], np.array([np.bincount(folded, load) for load in loads]), folded.max() + 1
    unit = 1e8 / max(np.maximum(loads, 0).sum(1).max(), 1e-300)  # scipy's flows are whole numbers of 32 bits
    piece, into, out, both = together(np.ones(len(a), bool)), count, count + 1, (np.concatenate([a, b]), np.concatenate([b, a]))
    holds = lambda most: csr_matrix((np.tile(np.where(a == b, 0, np.minimum(np.ceil(most * unit), 1e8)).astype(np.int32), 2), both), shape=(count + 2,) * 2)
    for load in loads:
        put = np.rint(load * unit).astype(np.int32)
        gives, takes = np.flatnonzero(put > 0), np.flatnonzero(put < 0)
        spare = np.abs(np.bincount(piece, put)).sum()  # what rounding leaves over in each piece of the network
        ends = np.concatenate([np.full(len(gives), into), takes]), np.concatenate([gives, np.full(len(takes), out)])
        left, stuck = holds(room) + csr_matrix((np.abs(put[np.concatenate([gives, takes])]), ends), shape=(count + 2,) * 2), put[gives].sum()
        while True:
            passed = maximum_flow(left, into, out)
            left, stuck = left - passed.flow, stuck - passed.flow_value
            if stuck <= spare:
                break
            left.eliminate_zeros()
            held = np.zeros(count + 2, bool)
            held[breadth_first_order(left, into, return_predecessors=False)] = True
            # On either side of the full links lie patches of the network, each with more gas, or less, than can cross to the rest.
            full = held[a] != held[b]
            patch = together(~full)
            size, over = np.bincount(patch, minlength=count), np.abs(np.bincount(patch, put, count)) / unit
            wide, fixed = (np.bincount(patch[a[which]], room[which], count) + np.bincount(patch[b[which]], room[which], count) for which in (full & free, full & ~free))
            by = np.divide(over - fixed, wide, out=np.ones(count), where=wide > 0)
            # The smaller of the two patches that a link joins says how much more has to cross it.
            one, other = patch[a], patch[b]
            share = np.where(size[one] <= size[other], by[one], by[other])
            wider = full & free & (share > 1 + 1e-6)
            if not wider.any():
                break  # held up at pipes whose size is known
            was = room.copy()
            room[wider] *= share[wider]
            need[wider] = room[wider]
            left += holds(room) - holds(was)  # what has got through stays where it is
    return need


def flows(count, a, b, k, put, start=None, tolerance=1e-6, rounds=60, reports=None, most=None, widest=1, rooms=None):
    """Flow on each link (from a to b) that balances every node and spends the least Σ K|q|³.

    Newton's method on the network's own equations (Todini and Pilati's form): each round solves one symmetric sparse
    system for the potentials. Links are held away from zero slope by `soft`, far below any flow that matters.

    `reports` is (B, y, weight): B q should come near y, and missing it by m costs weight·m²/2 besides. That leaves an extra
    `drive` on the links B counts, in the units of the potential, and it comes back with the rest.

    `rooms` is (C, room, weight): what C q comes to has only so much room, whichever way it goes, and going over by m costs weight·m²/2.
    With a great weight next to nothing goes over, but for gas that has no other way. There is one answer then too. What it takes to
    turn the rest away is in `drive`.

    `most` is the most that each link may lose, in the units of the potential, whatever it carries. Where more gas comes, the link is
    made wider, and up to `widest` times that costs nothing. Past that a valve holds gas back too, or a short 4-inch branch between two
    trunk lines would grow into a third one. The least that is spent still has one answer, wherever the rounds start, since a link's
    share of it never grows slower than in a straight line. The resistance that each link ends with comes back as `k`, and what its
    valve takes is in `drive`.
    """
    if most is not None and start is None:
        # Far from the answer nearly every link would lose the most it may, and say nothing of where the gas belongs.
        start = flows(count, a, b, k, put, None, tolerance, rounds, reports, rooms=rooms)[0]
    m = len(a)
    scale = np.abs(put).sum() / 2
    soft = 1e-7 * scale
    q = np.full(m, 1e-2 * scale) if start is None else start.copy()
    # One node of every connected piece is held at zero; pieces with nothing to balance are left still.
    union = merged(count, zip(a, b))
    _, ground = np.unique(union, return_index=True)
    free = np.setdiff1d(np.arange(count), ground)
    at = np.full(count, -1)
    at[free] = np.arange(len(free))
    off = np.zeros(union.max() + 1)
    np.add.at(off, union, put)
    size = np.bincount(union)
    put = put - (off / size)[union]
    rows, cols = np.concatenate([a, b]), np.concatenate([np.arange(m)] * 2)
    A = coo_matrix((np.concatenate([np.ones(m), -np.ones(m)]), (rows, cols)), shape=(count, m)).tocsr()[free]
    drive = np.zeros(m)
    nothing = csr_matrix((0, m)), np.zeros(0), np.zeros(0)
    (B, y, weight), (C, room, dear) = reports or nothing, rooms or nothing
    weight, dear = np.broadcast_to(weight, len(y)), np.broadcast_to(dear, len(room))
    told, full, p, near = B, np.zeros(0, int), np.zeros(len(y)), None
    for r in range(rounds):
        long = np.sqrt(q * q + soft * soft)
        now = k if most is None else np.clip(most / long**2, k / widest**2, k)
        # With half the slope on a link that loses the most it may, no round can raise what is spent.
        slope = np.where((now < k) & (now > k / widest**2), 1, 2) * now * long
        head = now * q * long
        W = csc_matrix((1 / slope, (np.arange(m), np.arange(m))), shape=(m, m))
        factor = splu((A @ W @ A.T).tocsc(), permc_spec="MMD_AT_PLUS_A", options={"SymmetricMode": True}, diag_pivot_thresh=0.0)
        still = q - head / slope
        step = factor.solve(put[free] - A @ still)
        was, full = full, np.flatnonzero(np.abs(C @ q) > room)
        if not np.array_equal(was, full):
            # What is full now counts as a report of just its room, and what no longer is counts for nothing.
            pull = np.zeros(len(room))
            pull[was] = p[len(y) :]
            told, p, near = vstack([B, C[full]], "csr"), np.concatenate([p[: len(y)], pull[full]]), None
        want, cost = np.concatenate([y, np.sign(C[full] @ q) * room[full]]), np.concatenate([weight, dear[full]])
        if len(want):
            # The drive is Bᵀp with p = weight·(y − B q), and q itself moves with it: one small dense system gives p. It costs most of
            # the round to write out and changes little from one to the next, so an old one leads the way to the new one's answer.
            G, own = (A @ W @ told.T).tocsc(), told @ W @ told.T
            each = LinearOperator(own.shape, lambda v: own @ v + v / cost - G.T @ factor.solve(G @ v), dtype=float)
            for old in (near is not None, False):
                if not old:
                    near = cho_factor(own.toarray() - G.T @ factor.solve(G.toarray()) + np.diag(1 / cost))
                p, unsettled = cg(each, want - told @ still - G.T @ step, p, rtol=1e-12, maxiter=20, M=LinearOperator(each.shape, lambda v: cho_solve(near, v), dtype=float))
                if not unsettled:
                    break
            step -= factor.solve(G @ p)
        drive = told.T @ p
        potential = np.zeros(count)
        potential[free] = step
        new = still + (potential[a] - potential[b] + drive) / slope
        change = np.abs(new - q).sum() / np.abs(new).sum()
        q = new
        if change < tolerance and np.array_equal(full, np.flatnonzero(np.abs(C @ q) > room)):
            break
    if most is not None:
        long = np.sqrt(q * q + soft * soft)
        now = np.clip(most / long**2, k / widest**2, k)
        k = np.minimum(now, most / long**2)
        drive = drive - (now - k) * q * long
    return q, potential, {"rounds": r + 1, "change": change, "imbalance": float(np.abs(A @ q - put[free]).max() / scale), "drive": drive, "k": k}


TRUNK = 0.8


def trunks(busy):
    """Numbers links, given busiest first, so that those carrying nearly as much as each other share a number: a trunk line
    keeps its size past a small delivery."""
    out, top, n = np.zeros(len(busy), int), None, -1
    for i, q in enumerate(busy):
        if top is None or q < TRUNK * top:
            top, n = q, n + 1
        out[i] = n
    return out


def stretches(busy, a, b):
    """Numbers links, given busiest first, so that a trunk's links share a number where they connect. Two lines far apart
    that happen to carry as much as each other are two trunks. `a` and `b` are the places each link joins."""
    out, n = np.zeros(len(busy), int), 0
    band = trunks(busy)
    for k in range(band.max() + 1 if len(band) else 0):
        mine = np.flatnonzero(band == k)
        places, ends = np.unique(np.concatenate([a[mine], b[mine]]), return_inverse=True)
        part = merged(len(places), zip(ends[: len(mine)], ends[len(mine) :]))[ends[: len(mine)]]
        _, first, number = np.unique(part, return_index=True, return_inverse=True)
        out[mine] = n + np.argsort(np.argsort(first))[number]
        n += len(first)
    return out


def stocks(filer, state, miles_long, reported, everyone, other=None):
    """The pipe each link's size comes from: what its operator reports in the link's state. Where it reports none there, its
    pipe for other products in that state stands in, then the sizes it has elsewhere, and for an operator that reports
    nothing, everyone's. Those three say only how common each size is, so they are scaled to the miles drawn.

    reported  {operator: {state: {inches: miles}}}, `other` is the same for other products and `everyone` is {inches: miles}
    Returns the name of each link's stock ("" for everyone's) and {name: {inches: miles}}.
    """
    label, out, borrowed = [], {}, set()
    for o, s in zip(filer, state):
        own, near = reported.get(o, {}), (other or {}).get(o, {})
        name = f"{o}, {s}" if s in own or s in near else str(o) if own else ""
        label.append(name)
        if name not in out:
            out[name] = own[s] if s in own else near[s] if s in near else sum(own.values(), Counter()) if own else everyone
            if s not in own:
                borrowed.add(name)
    label = np.array(label)
    for name in borrowed:
        scale = max(miles_long[label == name].sum(), 1e-9) / sum(out[name].values())
        out[name] = {inches: m * scale for inches, m in out[name].items()}
    return label, out


def left(stocked, owner, miles_long, inches, strands):
    """What each stock has left for the lines of no listed size (0 inches), once the listed ones have had theirs. A stock that these
    use up still says how common each size is."""
    out = {}
    for name, stock in stocked.items():
        mine = (owner == name) & (inches > 0)
        rest = Counter({float(d): m for d, m in stock.items()})
        for d, m in zip(inches[mine], (miles_long * strands)[mine]):
            size = min(rest, key=lambda q: abs(q - d))
            rest[size] = max(0.0, rest[size] - m)
        others = miles_long[(owner == name) & (inches == 0)].sum()
        out[name] = {d: m for d, m in rest.items() if m > 0} if sum(rest.values()) > 0.1 * others else stock
    return out


def yards(busy, a, b, miles_long, owner, stocked):
    """Each stock's links, the busiest first, how many pipes each has side by side, the trunk it is part of, and what size lies at a share
    of the way along all of the stock's pipe laid end to end, its widest first.

    busy     how much each link carries, between the places `a` and `b`
    owner    the name of each link's stock, and `stocked` is {name: {inches: miles}} (see `stocks`)
    """
    for name in np.unique(owner):
        mine = np.flatnonzero(owner == name)
        mine = mine[np.argsort(-busy[mine], kind="stable")]
        drawn, total = miles_long[mine].sum(), sum(stocked[name].values())
        # An operator with more pipe than drawn line runs pipes side by side. The extra ones go on its busiest lines.
        ratio = min(4.0, max(1.0, total / drawn)) if drawn > 0 else 1.0
        place = (np.cumsum(miles_long[mine]) - miles_long[mine] / 2) / max(drawn, 1e-9)
        order = sorted(stocked[name].items(), reverse=True)
        sizes, edge = np.array([d for d, _ in order], float), np.cumsum([m for _, m in order]) / total
        lies = lambda share, sizes=sizes, edge=edge: sizes[np.minimum(np.searchsorted(edge, share), len(sizes) - 1)]
        yield mine, int(ratio) + (place < ratio % 1), stretches(busy[mine], a[mine], b[mine]), lies


def diameters(busy, a, b, miles_long, owner, stocked):
    """Nominal size and number of like pipes side by side for each link, from the miles by size of the stock it draws on (see `yards`)."""
    inches, strands = np.zeros(len(busy)), np.ones(len(busy), int)
    for mine, many, trunk, lies in yards(busy, a, b, miles_long, owner, stocked):
        # Each trunk takes the size found at its own middle.
        pipe = miles_long[mine] * many
        length = np.bincount(trunk, pipe)
        inches[mine], strands[mine] = lies((np.cumsum(length) - length / 2) / max(pipe.sum(), 1e-9))[trunk], many
    return inches, strands


# A pipe less than this share as wide as the first of its line is no loop of it. It is one of the short lines to towns and plants that EIA's
# drawing leaves out, and stays out. Such a pipe carries next to nothing beside the first: with 0, 0.33, 0.5, 0.6 and 0.75 here the error at
# the borders of 2025 is 28.2, 28.1, 28.1, 28.0 and 27.7% before the fit.
LOOP = 0.5


def lanes(busy, a, b, miles_long, owner, stocked):
    """Nominal size of each pipe of each link, up to four side by side, the widest first and 0 where there is none, from the same stocks as
    `diameters`. They are laid lane by lane: one pipe along all of a company's lines, the busiest of them first, then a second along those
    that have two, and so on. So the pipes of one line need not be alike, as those of real ones aren't. Any too thin for a `LOOP` is left off."""
    sizes = np.zeros((len(busy), 4))
    for mine, many, trunk, lies in yards(busy, a, b, miles_long, owner, stocked):
        pipe, laid = max((miles_long[mine] * many).sum(), 1e-9), 0.0
        for lane in range(many.max()):
            length = np.bincount(trunk, miles_long[mine] * (many > lane))
            sizes[mine, lane] = np.where(many > lane, lies((laid + np.cumsum(length) - length / 2) / pipe)[trunk], 0)
            laid += length.sum()
    return sizes * (sizes >= LOOP * sizes[:, :1])


# How hard a trunk line is worked at its rated capacity: from 1,000 to 750 lb/in² between stations 70 miles apart.
PSI = 6894.757
RATED = ((1000 * PSI) ** 2 - (750 * PSI) ** 2) / 70
DAY = 28316.846592 / 86400  # a million cubic feet a day, in standard cubic metres a second


USUAL = 1000  # lb/in²: what a line without a published limit is held to


def capacity(inches, strands):
    """What a link can carry at the rated drop in pressure, in million cubic feet a day."""
    return np.sqrt(RATED / resistance(np.ones(len(inches)), inches, strands)) / DAY


def together(sizes, inches):
    """What pipes of these `sizes` side by side (see `lanes`) carry, as a share of what as many of `inches` across would."""
    each = np.where(sizes > 0, capacity(np.maximum(sizes, 1).ravel(), np.ones(sizes.size)).reshape(sizes.shape), 0)
    return each.sum(1) / capacity(inches, (sizes > 0).sum(1))


def thinnest(sizes):
    """The size of the thinnest of the pipes side by side."""
    return np.where(sizes > 0, sizes, np.inf).min(1)


def room(inches, strands, factor, limit=USUAL):
    """The most that a link can carry, with stations as close as they come, in standard cubic metres a second. That goes by its `limit`
    in lb/in², since gas at twice the pressure is twice as dense."""
    return np.sqrt(CLOSEST / RATED) * capacity(inches, strands) * factor * (limit / USUAL) * DAY


def overrun(q, most, guessed):
    """Which of the links whose size is only listed for the rest of their line have more gas coming than such a pipe can carry."""
    return guessed & (q > most)


def designed(a, b, a_state, b_state, operator, miles_long, q, listed, k=None):
    """What each link was built to carry, in million cubic feet a day: the capacity EIA lists for its operator over each border,
    taken through the operator's own lines in the states on both sides. A trunk line stands out this way even in a year when
    it is quiet. A state that takes in more than it passes on delivers the rest at the operator's line ends there.

    listed  {(operator, from state, to state): capacity}. Zero for an operator with nothing listed.
    k       how hard each link's pipe resists, once its size is known. Until then only its length counts.
    """
    crossing, touching = defaultdict(list), defaultdict(dict)
    for i, (name, m, n, s, t) in enumerate(zip(operator, a, b, a_state, b_state)):
        if s and t and s != t:
            # From the state first in the alphabet to the other.
            crossing[name, min(s, t), max(s, t)].append((m, n, q[i], i) if s < t else (n, m, -q[i], i))
        elif s and s == t:
            for place in (m, n):
                touching[name, place][s] = max(touching[name, place].get(s, 0), abs(q[i]))
    for (name, place), most in touching.items():
        for s, t in combinations(sorted(most), 2):
            crossing[name, s, t].append((place, place, min(most[s], most[t]), None))
    out, number, put = np.zeros(len(a)), {}, defaultdict(float)
    for (name, s, t), ways in crossing.items():
        there, back = listed.get((name, s, t), 0), listed.get((name, t, s), 0)
        if max(there, back) <= 0:
            continue
        # A line that runs both ways equally is taken the way its gas goes.
        way = 1 if there > back or (there == back and sum(v for *_, v, _ in ways) >= 0) else -1
        total = sum(abs(v) for *_, v, _ in ways)
        for m, n, v, i in ways:
            share = max(there, back) * (abs(v) / total if total else 1 / len(ways))
            put[number.setdefault((name, s, m), len(number))] -= way * share
            put[number.setdefault((name, t, n), len(number))] += way * share
            if i is not None:
                out[i] = share
    states = {(name, s) for name, s, _ in number}
    inside = [i for i in range(len(a)) if a_state[i] == b_state[i] and a[i] != b[i] and (operator[i], a_state[i]) in states]
    if not inside:
        return out
    m, n = (np.array([number.setdefault((operator[i], a_state[i], end[i]), len(number)) for i in inside]) for end in (a, b))
    count = len(number)
    gas, ends = np.zeros(count), np.bincount(np.concatenate([m, n]), minlength=count) == 1
    for place, v in put.items():
        gas[place], ends[place] = v, False
    piece = merged(count, zip(m, n))
    some = np.bincount(piece, ends) > 0
    left = np.where(some[piece], ends, True)
    gas -= left * (np.bincount(piece, gas) / np.bincount(piece, left))[piece]
    flow, _, _ = flows(count, m, n, np.maximum(miles_long, SHORTEST)[inside] if k is None else k[inside], gas, tolerance=1e-4)
    out[inside] = np.abs(flow)
    return out


# Stations usually stand 40 to 100 miles apart. A line that would need them closer than this, each taking gas from 500 back
# to 1,000 lb/in², is bigger than its estimate.
CLOSEST = ((1000 * PSI) ** 2 - (500 * PSI) ** 2) / 40


def losing(miles_long, limit, guessed):
    """The most squared pressure that each link may lose: what one station every 40 miles gives back, on a line that may hold
    `limit` lb/in². A piece of some yards loses more in the fittings at its ends than in its pipe, so it counts as 0.05 miles. No bound
    where the pipe's size is on a public list."""
    return np.where(guessed, CLOSEST * (limit / 1000) ** 2 * np.maximum(miles_long, 0.05), np.inf)


def fitted(q, inches, strands, factor, miles_long, owner, stocked, limit=USUAL):
    """Real sizes for the capacity each link should have: its estimate times `factor` (see `border_factors`), or more where
    its flow `q` needs more at its `limit`. Sizes come from the stock it draws on, side by side where one isn't enough. They only
    ever grow: a pipe can be held under what it could carry, never over it. A link takes a size only if its stock has as much
    of it as the link is long. Returns sizes, pipes side by side, and what is
    left for `factor` to make up."""
    short = np.sqrt(resistance(np.ones(len(q)), inches, strands) / factor**2 * q**2 / CLOSEST) / (limit / USUAL)
    want = capacity(inches, strands) * factor * np.maximum(1, short)
    small = want > capacity(inches, strands) * (1 + 1e-9)
    inches, strands = inches.copy(), strands.copy()
    for name in np.unique(owner):
        mine = np.flatnonzero((owner == name) & small)
        if not len(mine):
            continue
        stock = np.array(sorted(stocked[name]), float)
        each = capacity(stock, np.ones(len(stock)))
        now = np.minimum(np.searchsorted(stock, inches[mine]), len(stock) - 1)
        off = np.abs(np.log(want[mine, None] / (each * strands[mine, None])))
        scarce = np.array([stocked[name][d] for d in sorted(stocked[name])]) < (miles_long * strands)[mine, None]
        off[scarce & (np.arange(len(stock)) != now[:, None])] = np.inf
        pick = np.maximum(off.argmin(1), now)
        inches[mine] = stock[pick]
        strands[mine] = np.maximum(strands[mine], np.rint(want[mine] / each[pick]))
    return inches, strands, want / capacity(inches, strands)


def factors(a, b, a_state, b_state, operator, inches, strands, reported, limit, built, part=1.0):
    """What to multiply each link's capacity by. Its pipe is what its company reports, and that is taken for too little only where the link was
    `built` to carry more (see `designed`) than such a pipe can at its own `limit` in lb/in², with stations as close as they come. A company
    whose pipe can carry more over its borders than EIA reports is held under that (see `border_factors`). `part` is what the pipes of a link
    carry `together`, where they aren't all as wide as `inches`."""
    held = part * np.minimum(border_factors(a, b, a_state, b_state, operator, inches, strands, reported, part), 1)
    return np.maximum(built * DAY / room(inches, strands, 1, limit), held)


def border_factors(a, b, a_state, b_state, operator, inches, strands, reported, part=1.0):
    """How far each link's size has to be scaled so that its operator can carry what EIA reports over each state border.

    An operator crosses a border on a link with an end in each state, or at a place (`a` and `b`) where one of its links ends
    in one state and another begins in the next. There the smaller of the two is what it can carry.

    The factor found at a border is applied to the operator's links in both states, averaged where a state has several
    borders. An operator with no reported border capacity keeps its sizes. Returns a multiplier of each link's capacity.
    """
    own = capacity(inches, strands) * part
    factor = np.ones(len(inches))
    found = defaultdict(list)
    carried, meeting = defaultdict(float), defaultdict(lambda: defaultdict(float))
    for name, m, n, s, t, c in zip(operator, a, b, a_state, b_state, own):
        if s and t and s != t:
            carried[name, min(s, t), max(s, t)] += c
        elif s and s == t:
            for place in (m, n):
                meeting[name, place][s] = max(meeting[name, place][s], c)
    for (name, _), most in meeting.items():
        for s, t in combinations(sorted(most), 2):
            carried[name, s, t] += min(most[s], most[t])
    for (name, s, t), c in reported.items():
        have = carried.get((name, s, t), 0)
        if c > 0 and have > 0:
            for state in (s, t):
                found[name, state].append((c / have, c))
    where = np.where(a_state != "", a_state, b_state)
    for (name, state), fs in found.items():
        weight = sum(c for _, c in fs)
        f = np.exp(sum(c * np.log(x) for x, c in fs) / weight)
        factor[(operator == name) & (where == state)] = np.clip(f, 0.25, 4.0)
    return factor
