"""Puts Canada's gas network into the map's files beside the US one, and joins the two where their pipes cross the border.

    python3 -B web/scripts/national/join.py TWIN SOURCES [FOLDER]

Run it after build.py and fit.py, on the files they wrote. Nothing that is there changes but what crossed the border: EIA's flow at each crossing
was put in on one side as gas out of nowhere, and here it comes through a joint from the other side. The joint has a push, as every line over a
state border has (fit.py), for the year and for each month: the one that makes it carry just what EIA measured, which `pushes.ts` settles with the page's own solver. So
the gas in every pipe is what it was, and a line shut in Alberta is felt in Montana.

  lines.bin.gz     Canada's links come after the other gas links and before the liquids, and its points after all the others
  flow.bin.gz      its places and runs come after the others, and the joints last. `north` in the head of both files says where they start.
                   `brim` is the most that wells, stations and regulators fill a place to, where that is less than it may hold
  months.bin.gz    what each of its places puts in, and `push`, each joint's push in each month
  facts.json       its companies, stations, limits and provinces after the others, and `north`: where the network is from, and how near it comes to
                   what the Canada Energy Regulator and Statistics Canada measured
"""
import json
import math
import os
import re
import subprocess
import sys
from collections import Counter, defaultdict
from types import SimpleNamespace

import numpy as np
from scipy.sparse import coo_matrix, csc_matrix
from scipy.sparse.linalg import splu

import abroad
import build
import facts
import fit
import model
import network
import north
import stations
from build import UNIT, thin
from names import key, spoken
from network import MILE, albers

GRAVITY = 9.80665  # m/s², as in web/flow
LISTED = 7  # in `known`: a size from a document about the line, the same that gives its limit
FITTED = 8  # and the least common size that carries the line's gas
# A company's stations can stand on another's line where one firm runs both.
FAMILY = {
    "TRANSCANADA": ("TransCanada PipeLines", "NOVA Gas Transmission", "Foothills Pipe Lines"), "NGTL": ("NOVA Gas Transmission", "Foothills Pipe Lines"), "FOOTHILLS": ("Foothills Pipe Lines", "NOVA Gas Transmission"),
    "WESTCOAST": ("Westcoast Energy",), "SPECTRA ENERGY TRANSMISSION": ("Westcoast Energy",), "TRANSGAS": ("TransGas",), "TRANGAS": ("TransGas",), "ENBRIDGE GAS": ("Enbridge Gas",), "UNION GAS": ("Enbridge Gas",),
    "ALLIANCE": ("Alliance Pipeline",), "FORTISBC": ("FortisBC Energy",), "TQM": ("Trans Québec & Maritimes Pipeline",),
}
# What the register counts among gas pipelines' places and that pumps no gas along one.
NO_STATION = re.compile(r"\b(shop|MS \d+|LNG|pool|storage|extraction)\b", re.I)
# What each paper that gives a limit goes by: {(whose, year): number or address}.
NUMBER = {
    ("Ontario Energy Board", 2019): "EB-2019-0159", ("Transportation Safety Board of Canada", 2018): "P18H0088", ("Transportation Safety Board of Canada", 1996): "P95H0036",
    ("Oil & Gas Journal", 1991): "ANGTS prebuild expansion solves pressure constraints", ("Pembina Pipeline", 2026): "pembina.com/operations/pipelines/alliance-pipeline",
}
SURE = 0.35  # of a crossing's gas: a US place that lacks more of it isn't where it crosses
NEAR = 10000.0  # metres: the maps draw the lines no better than this
# The regulator's lengths, km, for each system: every pipe of it, side by side ones and branches too.
WHOLE = {"Canadian Mainline": "TransCanada (TC) Canadian Mainline", "NGTL": "NGTL System", "Foothills Pipe Lines": "Foothills", "Alliance Pipeline": "Alliance", "Westcoast": "Westcoast", "Trans Québec & Maritimes": "Trans Québec"}


def called(name):
    """A station's name as the register has it, as a person would write it."""
    name = re.sub(r"\s*\b(comp(ressor)?( and booster)? (stn|station|site)|compressor)\b\.?", "", re.sub(r"^UG - ", "", " ".join(name.split())), flags=re.I)
    name = re.sub(r"\s*-\s*", ", ", name.strip(" -"), count=1)
    return re.sub(r"[A-Za-zÀ-ÿ']+", lambda m: m.group() if re.fullmatch(r"CS|N|DE|RE|V", m.group()) else m.group().capitalize(), name) if name.isupper() else name


def standing(register):
    """The register's compressor stations, one for each place: what `build.stood` takes, and how each is said."""
    out = {}
    for (who, name), at in sorted(register.items()):
        lines = next((some for start, some in FAMILY.items() if who.startswith(start)), None)
        if lines and not NO_STATION.search(name):
            said = called(name)
            out.setdefault((round(at[0], 2), round(at[1], 2)), {"at": at, "hp": None, "units": None, "lines": [key(l) for l in lines], "reach": NEAR, "from": "NPRI", "said": said})
    return list(out.values())


class Provinces:
    """`north.Provinces`, with the nearest province for a point that the coarse outlines leave outside them all."""

    def __init__(self, n):
        self.n = n
        self.inside = np.flatnonzero(n.province != "")
        self.tree = north.cKDTree(n.spot[self.inside])

    def of(self, points):
        return self.n.province[self.inside[self.tree.query([albers(*p[:2]) for p in points])[1]]]


def shaped(n):
    """Canada's network as build.py's own steps take one."""
    lines, number, links = [], {}, []
    for i, (a, b, points) in enumerate(n.links):
        who = n.owner[i], int(n.way[i])
        if who not in number:
            number[who] = len(lines)
            lines.append(SimpleNamespace(operator=who[0], feature=0, label=""))
        links.append((number[who], a, b, points))
    state = np.array(n.province, dtype="<U2")
    c = SimpleNamespace(
        lines=lines, links=links, nodes=list(n.nodes), a=n.a, b=n.b, count=n.count, group=np.arange(n.count), state=state, group_state=state, states=Provinces(n), put=n.put, months=n.months,
        miles=n.miles, inches=n.inches, strands=n.strands, mix=n.mix.astype(int), known=np.where(n.known, LISTED, 0), operator=np.array([key(o) for o in n.owner]), k=n.k, q=n.q, paper=n.paper, psi=n.psi,
    )
    for name in ("way", "scale"):
        setattr(c, name, getattr(n, name))
    return c


def driven(count, a, b, k, put, drive, q, tolerance=1e-6, rounds=40):
    """`model.flows` with a push given on each link. Returns the flows and the potentials."""
    m, scale = len(a), np.abs(put).sum() / 2
    soft = 1e-7 * scale
    piece = model.merged(count, zip(a, b))
    _, ground = np.unique(piece, return_index=True)
    free = np.setdiff1d(np.arange(count), ground)
    put = put - (np.bincount(piece, put) / np.bincount(piece))[piece]
    A = coo_matrix((np.r_[np.ones(m), -np.ones(m)], (np.r_[a, b], np.r_[np.arange(m), np.arange(m)])), shape=(count, m)).tocsr()[free]
    for _ in range(rounds):
        long = np.sqrt(q * q + soft * soft)
        slope = 2 * k * long
        still = q + (drive - k * q * long) / slope
        W = csc_matrix((1 / slope, (np.arange(m), np.arange(m))), shape=(m, m))
        potential = np.zeros(count)
        potential[free] = splu((A @ W @ A.T).tocsc(), permc_spec="MMD_AT_PLUS_A", options={"SymmetricMode": True}, diag_pivot_thresh=0.0).solve(put[free] - A @ still)
        new = still + (potential[a] - potential[b]) / slope
        change, q = np.abs(new - q).sum() / np.abs(new).sum(), new
        if change < tolerance:
            return q, potential
    raise ValueError(f"the flows still moved by {change:.1e} after {rounds} rounds")


def pushes(a, b, k, q, potential, piece):
    """The push that makes each joint from a to b carry `q`, given the potentials on both sides of them all. Each piece of the network has its
    potentials from a zero of its own, and the zeros are set so that the pushes are as small as they can be."""
    short = k * q * np.abs(q) - (potential[a] - potential[b])
    used, at = np.unique(np.r_[piece[a], piece[b]], return_inverse=True)
    first, last = at[: len(a)], at[len(a) :]
    M = np.zeros((len(a), len(used)))
    M[np.arange(len(a)), first] += 1
    M[np.arange(len(a)), last] -= 1
    zeros = np.linalg.lstsq(M, short, rcond=None)[0]
    return short - M @ zeros


def crossing(towns, put, months, x, y):
    """The US place that takes in, or gives out, each crossing's gas: {town: place}. It is the one near the town whose gas is nearest to EIA's in
    the year and in each month, once those of the busier crossings are taken out. Where none has it, as at Massena, the town is left out. `towns` is {town: its 13 flows into the US, the year's first}."""
    rest, out = np.column_stack([put, months]), {}
    for town, v in sorted(towns.items(), key=lambda t: -np.abs(t[1]).max()):
        far = np.hypot(x - albers(*facts.PLACES[town])[0], y - albers(*facts.PLACES[town])[1])
        some = np.flatnonzero(far < 2 * model.NEAR)
        # A place can take gas for the country around it too, so what is over counts for less than what is missing.
        left = (rest[some] - v) * np.sign(v)
        off = np.where(left < 0, -left, 0.02 * left).sum(1) / np.abs(v).sum()
        best = int(off.argmin())
        if off[best] < SURE:
            out[town] = int(some[best])
            rest[some[best]] -= v
    return out


def brims(a, b, flow, height, top, station, zrt):
    """The most that wells, stations and regulators may fill each place to, lb/in², or 0 where that is all it may hold. Gas that stands still weighs on the low
    ground beyond: a place on a hill is filled only so far that the lowest place its gas can come to stays within its limit. Gas comes along a run
    either way, but not back through a station, and not past a regulator, which stands wherever the next place may hold less."""
    comes = defaultdict(list)  # the places that gas comes from
    for x, y, q in zip(a, b, flow):
        for up, down, along in ((x, y, q), (y, x, -q)):
            if top[up] == top[down] and not (along < 0 and station[up]):
                comes[down].append(up)
    foot = [None] * len(top)
    for low in sorted(range(len(top)), key=lambda i: height[i]):
        reached = [low] if foot[low] is None else []
        while reached:
            i = reached.pop()
            if foot[i] is None:
                foot[i] = height[low]
                reached += [j for j in comes[i] if foot[j] is None]
    drop = np.maximum(np.array(height, float) - np.array(foot, float), 0)
    # Not rounded: gas that runs downhill between two places would come to the second a hair over what it is filled to, and its well ease off.
    return np.where(drop > 0, np.array(top, float) * np.exp(-GRAVITY * drop / zrt), 0)


def main(twin, sources, folder):
    n = north.build(sources, facts.GasYear(twin))
    with open(f"{folder}/canada.json") as f:
        measured = json.load(f)
    joined(n, measured, twin, sources, folder)
    # OpenStreetMap's lines in Canada stay in their own file, and those that the map now has itself are marked there.
    print("%d of OpenStreetMap's lines, %d miles, give way" % abroad.twins(f"{folder}/../openstreetmap/canada-mexico.geojson.gz", folder))


def joined(n, measured, twin, sources, folder):
    head, flow, stored = fit.unpack(f"{folder}/flow.bin.gz")
    if "north" in head:
        raise SystemExit("Canada is on these already: run build.py and fit.py first")
    lhead, l, lstored = fit.unpack(f"{folder}/lines.bin.gz")
    mhead, m, _ = fit.unpack(f"{folder}/months.bin.gz")
    with open(f"{folder}/facts.json") as f:
        body = json.load(f)
    ground = facts.Terrain(sources)

    # Canada, by the steps of build.py.
    c = shaped(n)
    every = standing(n.stations)
    spots, parent = build.stood(c, every)
    for name in ("way", "scale", "paper", "psi"):
        v = getattr(c, name)
        setattr(c, name, np.concatenate([v, v[parent]]) if parent else v)
    c.limit = np.where(c.psi > 0, c.psi, model.USUAL)
    pumps = {int(c.group[node]) for _, _, node in spots.values()}
    # Where a crossing is, a place has to be too, whether or not any gas is put in there.
    places, runs, run, sign, before = build.reduced(c, pumps | {int(c.group[v]) for v in n.border.values()})
    number = {g: i for i, g in enumerate(places)}
    places, runs, tops, cut = build.levels(c, places, runs, run)

    # The crossings that both networks have a place for.
    G, P, R, C = lhead["gas"], head["places"], head["runs"], len(places)
    months = m["put"].reshape(P, 12).astype(float)
    towns = {t: np.array([-n.crosses[w].get(t, 0.0) for w in (None, *range(1, 13))]) for t in n.border}
    towns = {t: v for t, v in towns.items() if np.abs(v).max() > 0}
    south = crossing(towns, flow["put"].astype(float), months, flow["x"] * UNIT, flow["y"] * UNIT)
    names = sorted(south, key=lambda t: -abs(towns[t][0]))
    carried = np.array([towns[t] for t in names])  # into the US, the year's first
    put = np.r_[flow["put"].astype(float), build.placed(c.put, places, cut)]
    monthly = np.r_[months, build.placed(np.array(c.months), places, cut).T]
    ends = []
    for t, v in zip(names, carried):
        levels = cut.get(number[int(c.group[n.border[t]])], [number[int(c.group[n.border[t]])]])
        here = P + (levels[0] if v[0] > 0 else levels[-1])  # gas leaves by the lowest level and comes in at the highest, as `build.placed` has it
        put[south[t]] -= v[0]
        put[here] += v[0]
        monthly[south[t]] -= v[1:]
        monthly[here] += v[1:]
        ends.append((here, south[t]))
    a, b = np.r_[flow["a"], [P + r[0] for r in runs]], np.r_[flow["b"], [P + r[1] for r in runs]]
    k, bore, pipes = (np.r_[flow[w].astype(float), [r[i] for r in runs]] for w, i in (("k", 2), ("bore", 5), ("pipes", 6)))
    drive, q = np.r_[flow["drive"].astype(float), np.zeros(len(runs))], np.r_[flow["flow"].astype(float), [r[4] for r in runs]]
    # A joint is a piece of pipe as wide as the widest that it joins on the US side, and as long as a metering run.
    wide = [max(np.flatnonzero((a == s) | (b == s)), key=lambda r: bore[r] ** 2 * pipes[r]) for _, s in ends]
    tie = SimpleNamespace(a=np.array([e[0] for e in ends]), b=np.array([e[1] for e in ends]), bore=bore[wide], pipes=pipes[wide])
    tie.k = np.array([float(model.drag(d, 0, w, 2)) for d, w in zip(tie.bore, tie.pipes)])
    tie.volume = tie.bore**2 * math.pi / 4 * model.SHORTEST * MILE * tie.pipes

    # The pushes: both networks are solved apart with the crossings' gas put in, and then need nothing but a push to go on as they are.
    count, piece = P + C, model.merged(P + C, zip(a, b))
    lone = np.r_[flow["put"].astype(float), build.placed(c.put, places, cut)]
    alone = np.r_[months, build.placed(np.array(c.months), places, cut).T]
    push, moved = [], []
    for w in range(13):
        got, potential = driven(count, a, b, k, lone if w == 0 else alone[:, w - 1], drive, q)
        push.append(pushes(tie.a, tie.b, tie.k, carried[:, w], potential, piece))
        if w == 0:
            moved = [float(np.abs(got - q)[:R].max()), float(np.abs(got - q)[R:].max())]
    print(f"{len(names)} joints; solved apart, no US run is more than {moved[0]:.2g} m³/s from the fitted flows, and no Canadian one {moved[1]:.2g} from north.py's")

    # flow.bin.gz
    T = len(names)
    flow_out = {
        "a": np.r_[a, tie.a], "b": np.r_[b, tie.b], "k": np.r_[k, tie.k], "volume": np.r_[flow["volume"], [r[3] for r in runs], tie.volume], "flow": np.r_[q, carried[:, 0]],
        "bore": np.r_[bore, tie.bore], "pipes": np.r_[pipes, tie.pipes], "put": put, "wide": np.r_[flow["wide"], np.ones(len(runs) + T)], "drive": np.r_[drive, push[0]],
    }
    first = np.zeros(c.count, int)
    first[c.group[::-1]] = np.arange(len(c.nodes))[::-1]
    spot = np.array([albers(*c.nodes[first[g]][:2]) for g in places])
    heights = [ground.height(*c.nodes[first[g]][:2]) for g in places]
    metres_up = [round(max(h or 0, 0)) for h in heights]
    pumping, listed = np.zeros(C, int), []
    base, companies = len(body["companies"]), {x["name"]: i for i, x in enumerate(body["companies"])}
    for i, s in enumerate(every):
        if i not in spots:
            continue
        metres, link, node = spots[i]
        g = int(c.group[node])
        at, place = albers(*s["at"]), number[g]
        if place in cut:
            off = lambda j: build.away(c, j, s["at"])
            place, other = build.lifted(c, places, runs, run, cut[place], g, link, 0, off)
            if other != link:
                link, metres = other, off(other)
        pumping[place] = 1  # a station, with no power listed
        listed.append({"name": s["said"], "company": c.lines[c.links[link][0]].operator, "x": round(at[0] / UNIT), "y": round(at[1] / UNIT), "from": s["from"], "link": G + int(link), "metres": round(metres), "place": P + int(place)})
    flow_out |= {
        "height": np.r_[flow["height"], metres_up], "pumping": np.r_[flow["pumping"], pumping], "top": np.r_[flow["top"], [int(v) for v in tops]],
        "brim": np.r_[np.zeros(P), brims([r[0] for r in runs], [r[1] for r in runs], [r[4] for r in runs], metres_up, [int(v) for v in tops], pumping > 0, head["zrt"])],
        "x": np.r_[flow["x"], np.round(spot[:, 0] / UNIT).astype(int)], "y": np.r_[flow["y"], np.round(spot[:, 1] / UNIT).astype(int)],
        "run": np.r_[flow["run"], np.where(run >= 0, run + R + 1, 0)], "sign": np.r_[flow["sign"], np.where(sign < 0, 1, 0)], "before": np.r_[flow["before"], before],
        **{w: flow[w] for w in ("border", "across", "room")},
    }
    L = len(c.links)
    where = {"places": P, "runs": R, "joints": R + len(runs), "towns": names}
    size = {"flow.bin.gz": fit.pack(f"{folder}/flow.bin.gz", {**head, "places": P + C, "runs": R + len(runs) + T, "links": G + L, "north": where}, flow_out, stored | {"brim": stored["put"]})}

    # months.bin.gz
    p = build.Packer()
    p.add("put", "f", (monthly.astype("<f4").ravel().view("<u4") + np.uint32(0x80) & np.uint32(0xFFFFFF00)).view("<f4"))
    p.add("push", "f", np.array(push[1:]).ravel())
    size["months.bin.gz"] = p.write(f"{folder}/months.bin.gz", {**{w: v for w, v in mhead.items() if w != "arrays"}, "places": P + C})

    # lines.bin.gz
    def company(name):
        said = spoken(name) or "Company not named on the map"
        if said not in companies:
            companies[said] = len(body["companies"])
            body["companies"].append({"name": said, "miles": {}})
        return companies[said]

    codes = lhead["states"]
    codes += [s for s in sorted(set(c.state) - {""}) if s not in codes]
    who = [company(c.lines[x[0]].operator) for x in c.links]
    for i, miles in zip(who, c.miles):
        gas = body["companies"][i]["miles"]
        gas["gas"] = gas.get("gas", 0) + float(miles)
    for x in body["companies"]:
        x["miles"] = {w: round(v, 1) for w, v in x["miles"].items()}
    N = len(l["nodes"]) // 2
    shapes = [thin([albers(*q) for q in points], build.TOLERANCE)[1:-1] for *_, points in c.links]
    inner = np.array([(round(u / UNIT), round(v / UNIT)) for s in shapes for u, v in s], int).reshape(-1, 2)
    laid = [tuple(int(d) for d in sizes if d) for sizes in c.mix]
    mixes = [tuple(x) for x in lhead["mixes"]]
    mixes += sorted(set(laid) - {()} - set(mixes), reverse=True)
    mine = {
        "a": N + np.array([x[1] for x in c.links]), "b": N + np.array([x[2] for x in c.links]), "company": who, "layer": np.zeros(L, int), "kind": np.zeros(L, int), "state": [codes.index(c.state[x[1]]) for x in c.links],
        "miles": np.round(c.miles * 1000).astype(int), "inches": np.round(c.inches).astype(int), "strands": c.strands, "known": np.where(c.known > 0, c.known, FITTED), "feature": np.zeros(L, int),
        "mix": [mixes.index(x) + 1 if x else 0 for x in laid], "limit": np.where(c.paper >= 0, len(body["limits"]) + c.paper + 1, 0),
    }
    at = int(l["istart"][G])
    ends_at = np.cumsum([len(s) for s in shapes])
    lines_out = {w: np.r_[l[w][:G], v, l[w][G:]] for w, v in mine.items()}
    lines_out |= {
        "istart": np.r_[l["istart"][: G + 1], at + ends_at, l["istart"][G + 1 :] + ends_at[-1]], "inner": np.concatenate([l["inner"][: 2 * at], inner.ravel(), l["inner"][2 * at :]]),
        "nodes": np.r_[l["nodes"], np.array([(round(u / UNIT), round(v / UNIT)) for u, v in (albers(*q[:2]) for q in c.nodes)]).ravel()],
    }
    size["lines.bin.gz"] = fit.pack(f"{folder}/lines.bin.gz", {**lhead, "links": lhead["links"] + L, "nodes": N + len(c.nodes), "gas": G + L, "north": [G, G + L], "states": codes, "mixes": mixes}, {w: lines_out[w] for w in l}, lstored)

    # facts.json
    body["stations"] += listed
    body["limits"] += [{"psi": round(kpa / north.PSI), "by": by, "number": NUMBER[by, year], "year": year} for kpa, by, year in n.papers]
    body["states"] |= {code: n.provinces.names[code] for code in sorted(set(c.state) - {""})}
    body["north"] = said(n, c, measured, sources, names, carried, listed, heights)
    with open(f"{folder}/facts.json", "w") as f:
        json.dump(body, f, separators=(",", ":"), ensure_ascii=False)
    size["flow.bin.gz"], size["months.bin.gz"] = settled(folder)
    print(json.dumps({"bytes": size, "links": L, "places": C, "runs": len(runs), "stations": len(listed), "of": len(every), **{w: body["north"][w] for w in ("miles", "error", "without_height", "systems")}}, ensure_ascii=False, default=str))


def settled(folder):
    """Puts the joints' pushes right with the solver that the page runs (`pushes.ts`), which knows which state borders are full in a cold month."""
    script = os.path.join(os.path.dirname(os.path.abspath(__file__)), "pushes.ts")
    push = np.array(json.loads(subprocess.run(["bun", script, folder], timeout=3600, stdout=subprocess.PIPE, check=True).stdout))
    head, flow, stored = fit.unpack(f"{folder}/flow.bin.gz")
    flow["drive"] = np.r_[flow["drive"][: head["north"]["joints"]], push[0]]
    size = fit.pack(f"{folder}/flow.bin.gz", head, flow, stored)
    mhead, months, mstored = fit.unpack(f"{folder}/months.bin.gz")
    if months["push"].shape != push[1:].ravel().shape:
        raise SystemExit("there isn't a push for every joint and month")
    months["push"] = push[1:].ravel()
    return size, fit.pack(f"{folder}/months.bin.gz", mhead, months, mstored)


def missed(rows, reached=False):
    """How far the map is from what was measured, weighted by volume. Where no line of it passes, it carries nothing, unless only the places that
    it has `reached` are meant."""
    some = [(w, g or 0) for _, _, w, g, _ in rows if g is not None or not reached]
    return round(sum(abs(w - g) for w, g in some) / sum(w for w, _ in some), 4)


def others(c):
    """Every company with lines outside the great systems, the longest first: its route, its pipe, and how much of it is straight over a gap."""
    km, out = c.miles * MILE / 1000, []
    who = np.array([c.lines[x[0]].operator for x in c.links], dtype=object)
    for name in sorted(set(who[c.way < 0]), key=lambda w: -km[(who == w) & (c.way < 0)].sum()):
        on = (who == name) & (c.way < 0)
        out.append({"company": name, "in": sorted({c.state[x[1]] for x, mine in zip(c.links, on) if mine} - {""}), "km": round(km[on].sum()), "pipes": round((km * c.strands)[on].sum()), "unmapped": round(km[on & (c.scale == "gap")].sum())})
    return out


def said(n, c, measured, sources, names, carried, listed, heights):
    """What facts.json says of Canada's network. Flows are in millions of cubic metres a day."""
    day, km = 0.0864, MILE / 1000
    rows = north.against(n, measured)
    reported = {r[0].replace("\xa0", " ").strip(): int(r[6]) for r in north.read(f"{sources}/canada/cer-pipeline-attributes.csv")[1:] if "atural gas" in r[7] and r[6].isdigit()}
    systems = []
    for system in dict.fromkeys(w[0] for w in north.WAYS):
        on = np.array([w >= 0 and north.WAYS[w][0] == system for w in c.way])
        legs = [(length, much) for (w, *_), (path, much) in zip(n.legs, n.walked) if north.WAYS[w][0] == system for length in [network.length([north.lonlat(*v) for v in path]) * km]]
        entry = {"name": system, "company": north.WHOSE[system], "km": round(c.miles[on].sum() * km), "pipes": round((c.miles * c.strands)[on].sum() * km), "unmapped": round(sum(v for v, much in legs if much is None))}
        whole = next((v for name, v in reported.items() if system in WHOLE and name.startswith(WHOLE[system])), 0)
        systems.append(entry | ({"reported": whole} if whole else {}))
    sent = lambda some: {p: [round(v * day, 1) for v in two] for p, two in some.items()}
    return {
        "miles": round(float(c.miles.sum()), 1), "sized": round(float(c.miles[c.known > 0].sum()), 1), "limited": round(float(c.miles[c.psi > 0].sum()), 1), "stations": len(listed), "without_height": sum(h is None for h in heights),
        "systems": systems, "others": others(c),
        # What the regulator measured at each of its points beside what the map has there, none of it told to the solver. None: no line here passes the point.
        "points": [{"name": name, "measured": round(w, 1), **({} if g is None else {"solved": round(g, 1)}), **({"area": True} if name in north.AREAS else {})} for name, _, w, g, _ in rows],
        "error": missed(rows), "line_error": missed([r for r in rows if r[0] not in north.AREAS]), "area_error": missed([r for r in rows if r[0] in north.AREAS]), "reached_error": missed(rows, True),
        # The regulator lists more places than that: meters side by side count as one here.
        "listed": sum(p["layer"] == "gas" for p in measured["points"]),
        # What each province sends on beyond what it takes in, here and by Statistics Canada, in the year and in each month.
        "sent": sent(n.sent), "months": {p: [[round(v * day, 1) for v in s[p]] for s in n.sents] for p in n.sent},
        # How far the makers' own use had to be scaled to close the account.
        "off": round(float(n.off), 4),
        "crossings": [{"town": t, "into_us": round(float(v[0]) * day, 3), "months": [round(float(x) * day, 3) for x in v[1:]]} for t, v in zip(names, carried)],
    }


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.path.dirname(__file__), "../../data/national"))
