"""Canada's gas network for one year: whose line is whose, how wide, what goes in and out, and the flows that follow.

  routes           Natural Resources Canada's topographic maps (`canvec.py`)
  stations         the gas pipeline facilities in Environment Canada's National Pollutant Release Inventory, by name and place
  gas made, used,  Statistics Canada's table 25-10-0086, by province and month. What a province makes is put where its gas plants are,
  stored           by the carbon dioxide each one reports. What its industry burns goes to the plants that report it, the same way, and
                   what homes and shops burn to its towns, by people
  border           EIA's flow at each crossing, the same as on the US side

The topographic maps don't say whose a line is. The great systems are walked from station to station, by the register's own names for them, and
what the walk runs along is theirs. Every other line is named after the company that carries the gas where it lies.

The Canada Energy Regulator measures the flow at 32 places on these lines. Nothing here uses them: `against` holds the result to them.
"""
import csv
import io
import itertools
import json
import struct
import sys
import zipfile
from collections import Counter, defaultdict
from types import SimpleNamespace

import numpy as np
from scipy.spatial import cKDTree

import canvec
import facts
import model
from network import MILE, albers, length, lonlat

GAS_LINES = "4862"  # pipeline transportation of natural gas, in Canada's industry codes
PSI = 6.894757  # kilopascals
APART = 20.0  # km: no place on a line is farther than this from one where gas can come off
REACH = 60.0  # km: a plant or a town farther than this from every line isn't on the network
WIDEST = 48  # inches: no gas line in Canada is wider. Nothing on these maps is a town's own small main, so none is under 8.

PROVINCES = {"Alberta": "AB", "British Columbia": "BC", "Manitoba": "MB", "Ontario": "ON", "Quebec": "QC", "Saskatchewan": "SK"}


def read(path):
    with open(path, "rb") as f:
        raw = f.read()
    try:
        return list(csv.reader(io.StringIO(raw.decode("utf-8-sig"))))
    except UnicodeDecodeError:
        return list(csv.reader(io.StringIO(raw.decode("cp1252", "replace"))))


def register(path):
    """The stations of Canada's gas pipelines: {(company, name): (lon, lat)}, both in capitals. Nothing but names and places is read."""
    return {(r[2].strip().upper(), r[3].strip().upper()): (float(r[12]), float(r[11])) for r in read(path) if len(r) > 14 and r[14].startswith(GAS_LINES)}


TC, NGTL, WESTCOAST, ALLIANCE, UNION = "TRANSCANADA", "NGTL", "WESTCOAST", "ALLIANCE", "ENBRIDGE GAS"
# Places that are no station of the register's: where a system starts, ends or meets another.
ELSEWHERE = {
    "James River": (-114.74, 51.9475), "Empress": (-110.028, 50.6608), "Emerson": (-97.057, 49.0015), "Niagara": (-79.0693, 43.1922), "Chippawa": (-79.0546, 43.0046),
    "Iroquois": (-75.2667, 44.8556), "Philipsburg": (-73.0546, 45.0236), "Saint-Lazare": (-74.1249, 45.3713), "East Hereford": (-71.5, 45.033), "Kingsgate": (-116.187, 49.0015),
    "Monchy": (-107.544, 49.0004), "Huntingdon": (-122.22, 49.0034), "Elmore": (-101.588, 49.0), "Gordondale": (-119.568, 55.8643), "Fort Nelson": (-122.7, 58.65),
    "Aitken Creek": (-121.9156, 56.9552), "Fort McKay": (-111.62, 57.18), "Fort McMurray": (-111.38, 56.6), "Waterloo": (-72.516, 45.345), "Trois-Rivières": (-72.625, 46.353), "Saint-Augustin": (-71.469, 46.753),
}
# The station on this side of each of EIA's crossings that one of the great systems makes. The others are on the line nearest to them.
ACROSS = {
    "Eastport": "Kingsgate", "Noyes": "Emerson", "Sherwood": "Elmore", "Sumas": "Huntingdon", "Waddington": "Iroquois", "Port of Morgan": "Monchy",
    "Pittsburg": "East Hereford", "Grand Island": "Chippawa", "Highgate Springs": "Philipsburg", "Niagara Falls": "Niagara",
}
# What the systems are said to be built of: nominal inches, the most pressure they may hold in kPa, who says so, and when.
TSB = "Transportation Safety Board of Canada"
PRAIRIES = (48, 48, 42, 36, 34), 6895, TSB, 1996  # reports P94H0036, P95H0036 and P96H0012
SHIELD = (42, 36, 30), 6895, TSB, 1996
EAST = (), 6895, TSB, 1996
# The prebuild of the Alaska line. The journal gives its 42 inches for Alberta only, and its 1,260 psig as far as Monchy.
PREBUILD = (42,), 8687, "Oil & Gas Journal", 1991
SOUTH = (36, 30), 6453, TSB, 2018  # report P18H0088
# 338 km are 42 inches across and 1,221 km are 36. That the wider part comes first is our guess: nobody we found says where it lies.
RICH = (36,), 12017, "Pembina Pipeline", 2026
# Exhibit A, Tab 7, Attachment 1 of EB-2019-0159. The 42-inch line ends at Kirkwall.
TRUNK = (48, 42, 34, 26), 6160, "Ontario Energy Board", 2019
NARROWER = (48, 34, 26), 6160, "Ontario Energy Board", 2019
UNSAID = (), 0, "", 0
# Of these only the widest pipe is known, or the loops of one size that were laid beside older ones. They are at least that wide.
LOOPED = 48, "Canada Energy Regulator, 2021 NGTL System Expansion: loops of 1,219 mm on the Grande Prairie and Edson mainlines"
CORRIDOR = 42, "NGI on the North Central Corridor: 300 km of 42-inch pipe"
MONTNEY = 42, "National Energy Board, North Montney Mainline: 1,067 mm"
NORTHWEST = 36, "Canada Energy Regulator, North Corridor Expansion: a 36-inch loop on the Northwest Mainline"
COLUMBIA = 36, "Canada Energy Regulator on the Foothills South B.C. line, beside which 48-inch loops were laid"
QUEBEC = 30, "Offshore Technology, TQM System: 30 inches at its widest"
HEREFORD = 24, "Canada Energy Regulator, TQM's 24-inch line at Terrebonne"
LEAST = [
    ("Foothills Pipe Lines", "CROWSNEST", COLUMBIA), ("NGTL", "SATURN", LOOPED), ("NGTL", "Aitken Creek", MONTNEY), ("NGTL", "HIDDEN LAKE NORTH", NORTHWEST), ("NGTL", "MEIKLE RIVER", CORRIDOR),
    ("Trans Québec & Maritimes", "Saint-Lazare", QUEBEC), ("Trans Québec & Maritimes", "BLAINVILLE", HEREFORD),
]
# Each system as chains of places: (system, whose stations, the chain, how far its way may wind, what it is built of). A word is the one station
# of that company whose name starts with it. A way that winds more isn't on the maps: the straight line stands in for it.
WAYS = [
    ("Canadian Mainline", TC, ["Empress", "BURSTALL", "CABRI", "HERBERT", "CARON", "REGINA", "GRENFELL", "MOOSOMIN", "RAPID CITY", "PORTAGE LA PRAIRIE", "ILE DES CHENES"], 1.4, PRAIRIES),
    ("Canadian Mainline", TC, ["ILE DES CHENES", "SPRUCE", "FALCON LAKE", "KENORA", "VERMILION BAY", "DRYDEN COMP", "IGNACE", "MARTIN", "UPSALA", "EAGLEHEAD", "STATION 75", "JELLICOE", "GERALDTON", "KLOTZ LAKE", "HEARST", "CALSTOCK", "STATION 92", "KAPUSKASING", "SMOOTH ROCK FALLS", "TUNIS", "RAMORE", "SWASTIKA", "HAILEYBURY", "NORTH BAY"], 1.5, SHIELD),
    ("Canadian Mainline", TC, ["NORTH BAY", "STATION 119", "BRACEBRIDGE", "STATION 127", "MAPLE"], 1.5, EAST),
    ("Canadian Mainline", TC, ["NORTH BAY", "DEUX RIVIERES", "PEMBROKE", "STITTSVILLE", "IROQUOIS"], 1.5, EAST),
    ("Canadian Mainline", TC, ["MAPLE", "IROQUOIS", "CORNWALL", "LES CEDRES", "CANDIAC", "Philipsburg"], 1.5, EAST),
    ("Canadian Mainline", TC, ["ILE DES CHENES", "Emerson"], 1.5, EAST),
    ("Canadian Mainline", TC, ["IROQUOIS", "Iroquois"], 1.5, EAST),
    ("Canadian Mainline", TC, ["LES CEDRES", "Saint-Lazare"], 1.5, EAST),
    ("Canadian Mainline", TC, ["KIRKWALL", "STATION 211", "Niagara"], 1.5, EAST),
    ("Canadian Mainline", TC, ["STATION 211", "STATION 1703", "Chippawa"], 1.5, EAST),
    ("Foothills Pipe Lines", "FOOTHILLS", ["James River", "ACME", "CRAWLING VALLEY", "JENNER", "FOOTHILLS DE/RE", "RICHMOUND", "PIAPOT", "FRENCHMAN RIVER", "MONCHY", "Monchy"], 1.3, PREBUILD),
    ("Foothills Pipe Lines", "FOOTHILLS", ["CROWSNEST", "ELKO", "MOYIE", "Kingsgate"], 2.0, UNSAID),
    ("Alliance Pipeline", ALLIANCE, ["BLUEBERRY HILL", "GOLD CREEK", "WINDFALL", "WHITECOURT", "MORINVILLE", "IRMA", "KERROBERT"], 1.15, RICH),
    ("Alliance Pipeline", ALLIANCE, ["KERROBERT", "LOREBURN", "ESTLIN", "ALAMEDA", "Elmore"], 1.15, RICH),
    ("NGTL", NGTL, ["SATURN", "GROUNDBIRCH", "SADDLE HILLS", "GOLD CREEK", "LATORNELL", "BERLAND RIVER", "EMERSON CREEK", "SWARTZ CREEK", "WOLF LAKE", "NORDEGG", "VETCHLAND", "CLEARWATER", "SCHRADER CREEK"], 1.7, UNSAID),
    ("NGTL", NGTL, ["Aitken Creek", "SATURN"], 1.1, UNSAID),
    ("NGTL", NGTL, ["HIDDEN LAKE NORTH", "MEIKLE RIVER", "CARDINAL LAKE", "CLARKSON VALLEY", "VALLEYVIEW", "FOX CREEK", "KNIGHT", "LODGEPOLE", "CLEARWATER"], 1.6, UNSAID),
    ("NGTL", NGTL, ["MEIKLE RIVER", "OTTER LAKE", "GOODFISH", "WOODENHOUSE", "BUFFALO CREEK COMP", "Fort McKay"], 1.4, UNSAID),
    ("NGTL", NGTL, ["BENS LAKE", "SMOKY LAKE", "WANDERING RIVER", "LEISMER EAST", "Fort McMurray", "Fort McKay"], 1.7, UNSAID),
    ("NGTL", NGTL, ["BENS LAKE", "HANMORE LAKE", "FIELD LAKE", "BEHAN", "LEISMER EAST"], 1.4, UNSAID),
    ("NGTL", NGTL, ["BENS LAKE", "DUSTY LAKE", "GADSBY", "FARRELL LAKE", "OAKLAND", "PRINCESS"], 1.4, UNSAID),
    ("NGTL", NGTL, ["SCHRADER CREEK", "DIDSBURY", "BEISEKER", "HUSSAR", "PRINCESS", "RED DEER RIVER", "Empress"], 1.4, UNSAID),
    ("NGTL", NGTL, ["SCHRADER CREEK", "WINCHELL LAKE", "TURNER VALLEY", "CROWSNEST"], 1.6, UNSAID),
    ("Westcoast", WESTCOAST, ["Fort Nelson", "CS NO. N2", "CS NO. N3", "CSN4", "CSN5", "CS2 "], 1.8, UNSAID),
    ("Westcoast", WESTCOAST, ["CS2 ", "CS2B", "CS3", "CS4B", "CS5", "CS6A", "CS6B", "CS7", "CS8A", "CS8B", "CS9", "Huntingdon"], 1.8, SOUTH),
    ("Westcoast", WESTCOAST, ["CS2 ", "CS16", "CSA1", "Gordondale"], 1.8, UNSAID),
    ("Dawn to Parkway", UNION, ["UG - DAWN OPERATIONS", "UG - LOBO", "UG - BRIGHT", "KIRKWALL"], 1.4, TRUNK),
    ("Dawn to Parkway", UNION, ["KIRKWALL", "UG - PARKWAY (EAST)"], 1.4, NARROWER),
    ("Canadian Mainline", TC, ["UG - PARKWAY (EAST)", "MAPLE"], 1.4, EAST),
    ("Trans Québec & Maritimes", "TQM", ["Saint-Lazare", "BLAINVILLE", "Trois-Rivières", "Saint-Augustin"], 1.6, UNSAID),
    ("Trans Québec & Maritimes", "TQM", ["BLAINVILLE", "Waterloo", "East Hereford"], 1.7, UNSAID),
]
ALSO = {WESTCOAST: ("SPECTRA ENERGY TRANSMISSION",)}  # the same company under another name in the register
WHOSE = {
    "Canadian Mainline": "TransCanada PipeLines", "Foothills Pipe Lines": "Foothills Pipe Lines", "Alliance Pipeline": "Alliance Pipeline", "Westcoast": "Westcoast Energy",
    "Dawn to Parkway": "Enbridge Gas", "Trans Québec & Maritimes": "Trans Québec & Maritimes Pipeline", "NGTL": "NOVA Gas Transmission",
}
# Who carries the gas where no great system does: the one company with the province's transmission lines, or none where there are several.
LOCAL = {"SK": "TransGas", "MB": "Centra Gas Manitoba", "ON": "Enbridge Gas", "QC": "Énergir", "AB": ""}


def chains(stations):
    """The places that each way goes by: [[(lon, lat)]]. Fails where a name is no station or several."""

    def place(company, name):
        if name in ELSEWHERE:
            return ELSEWHERE[name]
        for who in (company, *ALSO.get(company, ()), TC, "FOOTHILLS", UNION):
            at = {p for (c, n), p in stations.items() if c.startswith(who) and n.startswith(name)}
            if len(at) == 1:
                return at.pop()
            if at:
                raise ValueError(f"{name} is {len(at)} stations of {who}: {sorted(at)}")
        raise ValueError(f"{name} is no station of {company}")

    return [[place(company, name) for name in chain] for _, company, chain, *_ in WAYS]


class Provinces(facts.States):
    """Which province a point is in, from Natural Earth's 1:50,000,000 outlines."""

    def __init__(self, path):
        stem = "ne_50m_admin_1_states_provinces"
        with zipfile.ZipFile(path) as z:
            shp, dbf = z.read(f"{stem}.shp"), z.read(f"{stem}.dbf")
        rows = [row for row, _ in canvec.shapes(shp, dbf)]
        self.codes, self.names, self.rings = [], {}, []
        for row, parts in canvec.shapes(shp, dbf):
            if row["iso_a2"] == "CA" and row["postal"] in {*PROVINCES.values(), "NB", "NS", "PE", "NL", "NT", "YT", "NU"}:
                self.codes.append(row["postal"])
                self.names[row["postal"]] = row["name"]
                self.rings.append([np.array(p) for p in parts])
        if len(rows) < 60 or set(PROVINCES.values()) - set(self.codes):
            raise ValueError(f"{path} has no outline of {set(PROVINCES.values()) - set(self.codes)}")


class Account:
    """Statistics Canada's gas account of each province, by month: thousands of cubic metres."""

    def __init__(self, path, year=facts.YEAR):
        self.of = defaultdict(float)
        with zipfile.ZipFile(path) as z, z.open("25100086.csv") as f:
            rows = csv.DictReader(io.TextIOWrapper(f, "utf-8-sig"))
            for r in rows:
                if r["REF_DATE"].startswith(str(year)) and r["Unit of measure"] == "Cubic metres" and r["VALUE"]:
                    self.of[r["GEO"], r["Supply and disposition"], int(r["REF_DATE"][5:7])] += float(r["VALUE"])

    def get(self, province, what, month=None):
        return sum(self.of.get((province, what, m), 0.0) for m in ((month,) if month else range(1, 13)))


MADE, STORED, TAKEN = "Marketable production, supply", "Withdrawals from storage, supply", "Injections to storage, disposition"
HOMES, SHOPS, WORKS = "Residential consumption", "Commercial consumption", "Industrial consumption"
PLANTS, FUEL, LOST = "Deliveries to natural gas processing plants, disposition", "Pipeline fuel, disposition", "Metering differences, line losses and adjustments, disposition"
SENT, GOT, ABROAD = "Deliveries to other provinces, disposition", "Receipts from other provinces, supply", "Exports to other countries"
# Industries whose carbon dioxide mostly comes from something else than gas: coal and coke, their own feedstock, or stone.
NOT_GAS = {"331110", "331313", "327310", "327410", "212114", "212210", "212232", "562210", "324190", "331410"}
# Power stations that burn coal or oil: nothing else tells them from those that burn gas.
COAL = ("BOUNDARY DAM", "POPLAR RIVER", "SHAND", "LINGAN", "POINT ACONI", "TRENTON", "TUPPER", "POINT TUPPER", "BELLEDUNE", "COLESON")
GAS_PLANTS = "211110"
# The gas stores on these lines, by the register's names for them.
STORES = {
    "AB": [(-111.1781, 50.5772), (-112.6649, 50.9669), (-112.0508, 53.5797), (-115.9763, 53.6994), (-113.0101, 51.5222)],
    "BC": [(-121.9156, 56.9552)], "ON": [(-82.218, 42.714), (-82.373, 42.845)], "QC": [(-71.5695, 46.5113), (-72.702, 46.3003)],
    "SK": [(-105.893, 52.338), (-102.775, 50.982), (-107.989, 51.555)],
}


def emitters(path, year):
    """What burns gas or makes it: [(province, (lon, lat), industry, tonnes of carbon dioxide a year)]. Reads no address and no contact."""
    out = []
    for r in read(path)[1:]:
        if r[1] == str(year) and r[5] in PROVINCES and r[7] and r[8] and r[26]:
            if r[10] not in NOT_GAS and not r[10].startswith(GAS_LINES) and not any(c in r[2].upper() for c in COAL):
                out.append((PROVINCES[r[5]], (float(r[8]), float(r[7])), r[10], float(r[26])))
    return out


def towns(path):
    """Places of over 5,000 people: [((lon, lat), people)]. Parts of a town are left out, since the town counts them."""
    with zipfile.ZipFile(path) as z:
        rows = [line.split("\t") for line in z.read("cities5000.txt").decode().splitlines()]
    return [((float(r[5]), float(r[4])), int(r[14])) for r in rows if r[8] == "CA" and not r[7].startswith("PPLX")]


def routes(sources):
    """The joined lines, whose they are and what they are built of."""
    stations = register(f"{sources}/canada/npri-locations.csv")
    every = [*canvec.lines(f"{sources}/canvec", "50K"), *canvec.lines(f"{sources}/canvec", "250K")]
    legs = [(w, p, q) for w, chain in enumerate(chains(stations)) for p, q in zip(chain, chain[1:])]
    walked = canvec.walks(every, [(p, q, WAYS[w][3]) for w, p, q in legs])
    rich = [w for w, way in enumerate(WAYS) if way[0] == "Alliance Pipeline"]
    # The maps stop short of the border here and there. The lines don't.
    last = {ELSEWHERE[here] for here in ACROSS.values()}
    walked = [(np.array([*path, albers(*q)]) if q in last and np.hypot(*(path[-1] - albers(*q))) > canvec.TOUCH else path, much) for (_, _, q), (path, much) in zip(legs, walked)]
    mine = [path for (w, *_), (path, _) in zip(legs, walked) if w in rich]
    net = canvec.network(every, [path for (w, *_), (path, _) in zip(legs, walked) if w not in rich], mine)
    nodes, links, scale, pipes = list(net.nodes), [l[1:] for l in net.links], list(net.scale), list(net.pipes)
    # Alliance carries its gas at nearly twice the others' pressure and gives none off on the way, so it is a line by itself.
    ends, way = {}, [-1] * len(links)
    for (w, p, q), (path, much) in zip(legs, walked):
        if w in rich:
            for at in (p, q):
                if at not in ends:
                    ends[at] = len(nodes)
                    nodes.append(at)
            links.append((ends[p], ends[q], [p, *(lonlat(*v) for v in path[1:-1]), q]))
            scale.append("gap" if much is None else "other")
            pipes.append(0)
            way.append(w)
    # Which way each of the others runs along.
    along = {w: cKDTree(np.concatenate([canvec.dense([lonlat(*v) for v in path]) for (v, *_), (path, _) in zip(legs, walked) if v == w])) for w in range(len(WAYS)) if w not in rich}
    also = [-1] * len(links)
    for i, (_, _, points) in enumerate(links[: len(net.links)]):
        p = canvec.dense(points)
        near = {w: (tree.query(p)[0] < canvec.ALONG).mean() for w, tree in along.items()}
        best = max(near, key=near.get)
        if near[best] > 0.7:
            way[i] = best
            also[i] = second({w: v for w, v in near.items() if v > 0.7}, best)
    return SimpleNamespace(nodes=nodes, links=links, scale=np.array(scale), pipes=np.array(pipes), way=np.array(way), also=np.array(also), joins=net.joins, left=net.left, stations=stations, legs=legs, walked=walked)


def spaced(nodes, links, apart=APART * 1000):
    """The same lines with a place at least every `apart` metres. Returns the links and, for each, the one it was part of."""
    nodes, out, parent = list(nodes), [], []
    for i, (a, b, points) in enumerate(links):
        xy = np.array([albers(*p) for p in points])
        gone = np.r_[0, np.cumsum(np.hypot(*np.diff(xy, axis=0).T))]
        many = max(1, int(np.ceil(gone[-1] / apart)))
        at = sorted({int(np.searchsorted(gone, gone[-1] * k / many)) for k in range(1, many)} - {0, len(points) - 1})
        ends = [a]
        for k in at:
            ends.append(len(nodes))
            nodes.append(points[k])
        ends.append(b)
        for (j, k), (u, v) in zip(zip([0, *at], [*at, len(points) - 1]), zip(ends, ends[1:])):
            out.append((u, v, points[j : k + 1]))
            parent.append(i)
    return nodes, out, np.array(parent)


def owned(a, b, way, province, spot):
    """Whose each link is."""
    who = np.array([WHOSE[WAYS[w][0]] if w >= 0 else "" for w in way], dtype=object)
    lon, lat = np.array([lonlat(*(spot[u] + spot[v]) / 2) for u, v in zip(a, b)]).T
    for i in np.flatnonzero(who == ""):
        where = province[a[i]]
        who[i] = LOCAL[where] if where != "BC" else "Pacific Northern Gas" if lat[i] > 53.9 and lon[i] < -123.2 else "FortisBC Energy" if lat[i] < 51 else WHOSE["Westcoast"]
    return who


def crossings(points):
    """EIA's border points with Canada among `facts.GasYear.points`: {town: million cubic feet into Canada}."""
    out = Counter()
    for (town, _, kind), v in points.items():
        if kind in ("pipe-in", "pipe-out") and town in facts.PLACES and facts.PLACES[town][1] > 40:
            out[town] += v if kind == "pipe-out" else -v
    return out


def second(near, best):
    """The other system that has a line of its own on the way of a listed one, or -1. A document gives the one system's pipe and no more, so the
    other's gas can't be put in it: from James River to Empress, NGTL's lines lie beside the one pipe of Foothills. `near` has how much of the link
    each way runs along."""
    if not WAYS[best][4][0]:
        return -1  # as wide as its gas needs, whoever's it is
    others = [w for w in near if WAYS[w][0] != WAYS[best][0] and not WAYS[w][4][0]]
    return max(others, key=near.get, default=-1)


def build(sources, year):
    """Canada's network. `year` is a `facts.GasYear`, for the flow at each border crossing."""
    net = routes(sources)
    nodes, links, parent = spaced(net.nodes, net.links)
    # Where a second system has a line on the same way, that is a link of its own between the same places.
    twice = np.flatnonzero(net.also[parent] >= 0)
    beside = {len(links) + n: int(i) for n, i in enumerate(twice)}
    way, pipes, scale = (np.r_[v[parent], more] for v, more in ((net.way, net.also[parent[twice]]), (net.pipes, np.zeros(len(twice), int)), (net.scale, net.scale[parent[twice]])))
    links = links + [links[i] for i in twice]
    a, b = np.array([l[:2] for l in links]).T
    count, spot = len(nodes), np.array([albers(*n) for n in nodes])
    provinces = Provinces(f"{sources}/canada/ne_50m_admin_1_states_provinces.zip")
    province = provinces.of(nodes)
    # The outlines are too coarse for the last kilometres at the border and the shore.
    inside = np.flatnonzero(province != "")
    province = province[inside[cKDTree(spot[inside]).query(spot)[1]]]
    miles = np.array([length(points) for *_, points in links])
    owner = owned(a, b, way, province, spot)
    piece = model.merged(count, zip(a, b))
    rich = np.zeros(count, bool)
    rich[np.r_[a, b][np.r_[way, way] >= 0][[WAYS[w][0] == "Alliance Pipeline" for w in np.r_[way, way][np.r_[way, way] >= 0]]]] = True
    account = Account(f"{sources}/canada/statcan-25100086.zip")
    burns = emitters(f"{sources}/canada/ghgrp-facilities.csv", facts.YEAR - 1)
    people = towns(f"{sources}/canada/cities5000.zip")
    home = provinces.of([p for p, _ in people])
    plain = np.flatnonzero(~rich)
    tree = cKDTree(spot[plain])
    notes = defaultdict(float)

    def on(places):
        """The place on the lines nearest to each, or -1 where none is within reach."""
        d, k = tree.query([albers(*p) for p in places])
        return np.where(d < REACH * 1000, plain[k], -1)

    def spread(codes, places, weights):
        """{province: what part of it each place on the lines has}."""
        at, out = on(places), {}
        for c in PROVINCES.values():
            put = np.zeros(count)
            for n, w, mine in zip(at, weights, np.asarray(codes) == c):
                if mine and n >= 0:
                    put[n] += w
                elif mine:
                    notes[f"{c} out of reach"] += w
            if put.sum():
                out[c] = put / put.sum()
        return out

    live = spread(home, [p for p, _ in people], [n for _, n in people])
    plants = [e for e in burns if e[2] == GAS_PLANTS]
    works = [e for e in burns if e[2] != GAS_PLANTS]
    make = spread([e[0] for e in plants], [e[1] for e in plants], [e[3] for e in plants])
    work = spread([e[0] for e in works], [e[1] for e in works], [e[3] for e in works])
    stations = [(p, provinces.of([p])[0]) for p in net.stations.values()]
    drive = spread([c for _, c in stations], [p for p, _ in stations], [1.0] * len(stations))
    keep = spread([c for c, some in STORES.items() for _ in some], [p for some in STORES.values() for p in some], [1.0 for some in STORES.values() for _ in some])
    towns_at = {t: int(n) for t, n in zip(facts.PLACES, on(facts.PLACES.values()))}
    line = np.flatnonzero(rich)
    border = int(line[np.hypot(*(spot[line] - albers(*ELSEWHERE["Elmore"])).T).argmin()])
    towns_at |= {t: border if here == "Elmore" else int(on([ELSEWHERE[here]])[0]) for t, here in ACROSS.items()}
    # Alliance takes its gas in along the first of its stations, out of what the plants nearest to them make.
    first = [p for w, p, _ in net.legs if WAYS[w][0] == "Alliance Pipeline"][:4]
    intake = np.array([line[np.hypot(*(spot[line] - albers(*p)).T).argmin()] for p in first])
    days = dict(enumerate(facts.DAYS, 1))
    makers = ("AB", "BC", "SK")

    def load(month=None):
        """What each place puts in, cubic metres a second, on an average day of the year or of one month."""
        m3s = 1000 / ((days[month] if month else sum(days.values())) * 86400)
        mmcf = model.M3S * 365 / (days[month] if month else 365)
        put, use, burnt = np.zeros(count), {}, np.zeros(count)
        for town, v in crossings(year.points(month)).items():
            n = towns_at[town]
            if n < 0:
                notes["border out of reach"] += v if month is None else 0
                continue
            put[n] += v * mmcf
        for name, c in PROVINCES.items():
            got = lambda what: account.get(name, what, month) * m3s
            lay = lambda share, v: put.__iadd__(share[c] * v) if c in share else put.__iadd__(live[c] * v)
            lay(make, got(MADE))
            lay(keep, got(STORED) - got(TAKEN))
            lay(drive, -got(FUEL))
            lay(make, -got(PLANTS))
            if c == "BC":
                # What the liquefaction plant at Kitimat took came by Coastal GasLink, which no map here has: it leaves where that line starts.
                put[on([next(p for (who, _), p in net.stations.items() if who.startswith("COASTAL"))])[0]] -= got(ABROAD)
            use[c] = np.zeros(count), got(HOMES) + got(SHOPS) + got(WORKS)
            use[c][0][:] = live[c] * (got(HOMES) + got(SHOPS)) + work[c] * got(WORKS)
        # The account leaves something over. It is closed on what the three provinces that make the gas are said to use: that counts the gas that
        # plants there make and burn themselves, which no pipeline sees. The others use what Statistics Canada says they do.
        for c in set(use) - set(makers):
            burnt += use[c][0]
        put -= burnt
        scale = put.sum() / sum(use[c][1] for c in makers)
        for c in makers:
            put -= use[c][0] * scale
            burnt += use[c][0] * scale
        # Alliance's gas comes out of the same plants.
        sold = -put[border]
        source = np.maximum(put, 0) * np.exp(-np.hypot(*(spot[:, None] - spot[intake][None]).transpose(2, 0, 1)).min(1) / 50e3) * ~rich
        put -= source * sold / source.sum()
        put[intake] += sold / len(intake)
        # What each province sends on, all told, next to what Statistics Canada says it does.
        sent = {c: (float(put[province == c].sum()), (account.get(name, SENT, month) - account.get(name, GOT, month)) * m3s) for name, c in PROVINCES.items()}
        return model.level(put, piece), scale - 1, sent, burnt

    put, off, sent, burnt = load()
    each = [load(m) for m in days]
    months = [m for m, *_ in each]

    # Sizes: what a document says, or else the pipe that the busiest month needs.
    said = [WAYS[w][4] if w >= 0 else UNSAID for w in way]
    papers = sorted({x[1:] for x in said if x[1]})
    at_least = {(system, first): d for system, first, (d, _) in LEAST}
    least = np.array([at_least.get((WAYS[w][0], WAYS[w][2][0]), 0) if w >= 0 else 0 for w in way])
    limit = np.array([s[1] / PSI if s[1] else model.USUAL for s in said])
    known = np.array([bool(s[0]) for s in said])
    wide = max(4, max(len(s[0]) for s in said))
    mix = np.array([(*s[0], *[0] * (wide - len(s[0]))) for s in said], float)
    km = np.cumsum([0, *[length([p, q]) * MILE / 1000 for w, p, q in net.legs if WAYS[w][0] == "Alliance Pipeline"]])
    legs = [(p, q) for w, p, q in net.legs if WAYS[w][0] == "Alliance Pipeline"]
    for i in np.flatnonzero([w >= 0 and WAYS[w][0] == "Alliance Pipeline" for w in way]):
        # Its first 338 km are wider.
        mid = (spot[a[i]] + spot[b[i]]) / 2
        leg = min(range(len(legs)), key=lambda k: sum(np.hypot(*(mid - albers(*e))) for e in legs[k]))
        mix[i, 0] = 42 if km[leg] < 338 else 36
    # A local line starts out at the least size and is made only as wide as its gas needs. Begun as wide as a trunk line it is a short cut, and would
    # be made wide for the gas that takes it.
    inches = np.where(known, mix[:, 0], np.maximum(least, np.where(way >= 0, 24.0, 8.0)))
    strands = np.where(known, (mix > 0).sum(1), np.maximum(pipes, 1)).astype(int)
    factor = np.ones(len(links))
    factor[known] = model.together(mix[known], inches[known])
    sizes = np.array([d for d in facts.PIPE_SIZES if 8 <= d <= WIDEST], float)
    degree = np.bincount(np.r_[a, b], minlength=count)
    joints = (degree[a] > 2).astype(int) + (degree[b] > 2)
    guess, last = ~known, None
    # Four rounds to settle on the sizes, and then only wider, until none is too thin for the gas that the last change sent its way.
    for turn in itertools.count():
        k = model.resistance(miles, inches, strands, joints) / factor**2
        last, potential, solved = model.flows(count, a, b, k, put, last)
        most = np.abs(last)
        for m in months:
            most = np.maximum(most, np.abs(model.flows(count, a, b, k, m, last)[0]))
        thin = 0
        for i in np.flatnonzero(guess):
            want = most[i]
            if i in beside:
                # The two share the gas by how easily it goes through each, so this one takes what the listed pipe beside it has no room for.
                j = beside[i]
                want += most[j] - model.room(inches[[j]], strands[[j]], factor[j], min(limit[i], limit[j]))[0]
            if turn >= 4 and model.room(inches[[i]], strands[[i]], 1.0, limit[i])[0] >= want:
                continue
            thin += 1
            need = model.room(sizes, np.full(len(sizes), strands[i]), 1.0, limit[i])
            fits = np.flatnonzero(need >= want)
            while not len(fits):
                strands[i] += 1
                need = model.room(sizes, np.full(len(sizes), strands[i]), 1.0, limit[i])
                fits = np.flatnonzero(need >= want)
            inches[i] = max(sizes[fits[0]], least[i])
        if not thin:
            break
    k = model.resistance(miles, inches, strands, joints) / factor**2
    q, potential, solved = model.flows(count, a, b, k, put, last)
    mix[guess] = 0
    return SimpleNamespace(
        border={t: n for t, n in towns_at.items() if n >= 0}, crosses={m: {t: v * model.M3S * 365 / (days[m] if m else 365) for t, v in crossings(year.points(m)).items()} for m in (None, *days)},
        # What a document says of each link's pressure, lb/in², or 0, and which of `papers` it is.
        psi=np.array([round(x[1] / PSI) for x in said]), paper=np.array([papers.index(x[1:]) if x[1] else -1 for x in said]), papers=papers,
        nodes=nodes, links=links, way=way, scale=scale, beside=beside, owner=owner, province=province, provinces=provinces, a=a, b=b, count=count, miles=miles, put=put, months=months, off=off, offs=[o for _, o, *_ in each], sent=sent, sents=[s for *_, s, _ in each], burnt=burnt,
        inches=inches, strands=strands, mix=mix, factor=factor, k=k, q=q, potential=potential, solved=solved, known=known, limit=limit, joins=net.joins, left=net.left, stations=net.stations, legs=net.legs, walked=net.walked,
        spot=spot, notes=dict(notes), account=account, piece=piece, rich=rich,
    )


# The regulator's figures for a part of NGTL's system and not for one line. Three are what is used there: the box it lies in, west, south, east
# and north. The two for the oil sands count as one. "North and East" is what is used within Alberta outside Calgary and Edmonton, the oil sands
# included. "Upstream of James River" is what comes down to there from the north-west, Alliance's gas left out. The boxes are ours: the regulator
# draws none.
FAR_OFF = 3000.0  # metres
# Whose line each of the regulator's companies has here. Campus Energy's own two lines at Suffield aren't on these maps.
LINES = {
    "Alliance": ("Alliance Pipeline",), "Foothills": ("Foothills Pipe Lines", "NOVA Gas Transmission"), "NGTL": ("NOVA Gas Transmission", ""),
    "TransCanada": ("TransCanada PipeLines", "Enbridge Gas", "Foothills Pipe Lines", "NOVA Gas Transmission"),
    "Trans Qu": ("Trans Québec & Maritimes Pipeline",), "Westcoast": ("Westcoast Energy", "NOVA Gas Transmission"), "Maritimes": (), "Campus": (),
}
BRANCHES = {"Kingsvale": ("FortisBC Energy",)}  # named after the line that they leave
BOXES = {"Calgary": (-114.7, 50.5, -113.5, 51.6), "Edmonton": (-114.5, 52.9, -112.9, 54.0), "Oil sands (Liege and Kirby)": (-113.3, 54.9, -109.0, 58.0)}
AREAS = {*BOXES, "Upstream of James River", "North and East"}
# What leaves NGTL eastward, by the regulator's own account of it: to the Mainline near Empress and to Foothills near McNeill.
EAST_GATE = "TransCanada PipeLines", "Foothills Pipe Lines"


def against(n, measured):
    """The regulator's flow at each of its places beside the one in the model on the line there: [(name, company, measured, solved, metres off)], in
    millions of cubic metres a day, or None where the lines here don't come. Meters that stand side by side count as one. At a place where lines
    meet, the one that leaves it the way the regulator says is meant. `measured` is canada.json."""
    dense = [canvec.dense(points) for *_, points in n.links]
    tree, of = cKDTree(np.concatenate(dense)), np.repeat(np.arange(len(dense)), [len(d) for d in dense])
    # What goes past a place on a way that two systems share is the gas of both.
    passes = {i: float(q) for i, q in enumerate(n.q)}
    for i, j in n.beside.items():
        passes[i] = passes[j] = float(n.q[i]) + float(n.q[j])
    passes = {i: abs(q) for i, q in passes.items()}
    rows, out = {}, []
    for p in measured["points"]:
        if p["layer"] == "gas":
            name = {"Emerson I": "Emerson I and II", "Emerson II": "Emerson I and II", "OSDA Liege": "Oil sands (Liege and Kirby)", "OSDA Kirby": "Oil sands (Liege and Kirby)"}.get(p["name"], p["name"])
            # Two ways at one place are against each other.
            most = max(p["flows"], key=lambda f: f["volume"])
            back = sum(f["volume"] for f in p["flows"] if f is not most and f["way"] != most["way"]) if len(p["flows"]) == 2 and name != "FortisBC and Huntingdon" else -sum(f["volume"] for f in p["flows"] if f is not most)
            rows[name] = p["company"], rows.get(name, (0, 0))[1] + (most["volume"] - back) / 1000, (p["lon"], p["lat"]), most["way"]
    lon, lat = np.array(n.nodes).T
    for name, (who, whole, at, way) in rows.items():
        if name in BOXES or name == "North and East":
            within = {box: (lon > w) & (lon < e) & (lat > s) & (lat < top) for box, (w, s, e, top) in BOXES.items()}
            here = within[name] if name in BOXES else (n.province == "AB") & ~within["Calgary"] & ~within["Edmonton"]
            out.append((name, who, whole, float(n.burnt[here].sum()) * 0.0864, 0.0))
            continue
        if name == "East Gate":
            out.append((name, who, whole, sum(float(q) * (1 if u == "AB" else -1) for q, u, v, o in zip(n.q, n.province[n.a], n.province[n.b], n.owner) if {u, v} == {"AB", "SK"} and o in EAST_GATE) * 0.0864, 0.0))
            continue
        if name == "Upstream of James River":
            up = (lat > at[1]) & (lon < at[0]) & ~n.rich & np.isin(n.province, ("AB", "BC"))
            # Out of that corner and into the rest of Alberta.
            down = sum(float(q) * (int(u) - int(v)) for q, u, v, x, y in zip(n.q, up[n.a], up[n.b], n.province[n.a], n.province[n.b]) if u != v and x == y == "AB")
            out.append((name, who, whole, down * 0.0864, 0.0))
            continue
        owners = BRANCHES.get(name) or next(lines for start, lines in LINES.items() if who.startswith(start))
        j = np.array(tree.query_ball_point(albers(*at), FAR_OFF), int)
        j = j[np.isin(n.owner[of[j]], owners)] if len(owners) else j[:0]
        if not len(j):
            out.append((name, who, whole, None, None))
            continue
        d = np.hypot(*(tree.data[j] - albers(*at)).T)
        near = set(of[j].tolist())
        here = np.array(albers(*at))
        toward = np.array([("east" in way) - ("west" in way), ("north" in way) - ("south" in way)], float)
        ahead = [i for i in near if np.dot(dense[i][[0, -1]].mean(0) - here, toward) > 0] or near
        out.append((name, who, whole, max(passes[i] for i in ahead) * 0.0864, float(d.min())))
    return out


if __name__ == "__main__":
    twin, sources = sys.argv[1:3]
    n = build(sources, facts.GasYear(twin))
    km = n.miles * MILE / 1000
    print(f"{n.count} places, {len(n.links)} links, {km.sum():,.0f} km; joins {dict(n.joins)}; solved {n.solved}")
    print("whose", {w or "not named": round(km[n.owner == w].sum()) for w in sorted(set(n.owner))})
    print(f"makers' use scaled by {n.off:+.1%}, by month", [f"{o:+.1%}" for o in n.offs])
    print("sent on, million m³ a day, here and by Statistics Canada", {c: (round(x * 0.0864, 1), round(y * 0.0864, 1)) for c, (x, y) in n.sent.items()})
    print("furthest off in a month", {c: round(max((s[c][0] - s[c][1] for s in n.sents), key=abs) * 0.0864, 1) for c in n.sent})
    print("notes", {k: round(v) for k, v in n.notes.items()})
    pairs = Counter()
    for q, u, v in zip(n.q, n.province[n.a], n.province[n.b]):
        if u != v and u and v:
            pairs[min(u, v), max(u, v)] += q * 0.0864 * (1 if u < v else -1)
    print("between provinces, million m³ a day", {f"{s}-{t}": round(v, 1) for (s, t), v in pairs.items()})
    with open(f"{sys.path[0]}/../../data/national/canada.json") as f:
        rows = against(n, json.load(f))
    for name, who, want, got, off in rows:
        print(f"   {name[:38]:38} {who[:28]:28} measured {want:7.1f}  solved {'     no line here' if got is None else f'{got:7.1f}  {off:7.0f} m off'}")
    for what, some in (("lines", [r for r in rows if r[0] not in AREAS]), ("areas", [r for r in rows if r[0] in AREAS]), ("all", rows)):
        near = [(w, g) for _, _, w, g, _ in some if g is not None]
        print(f"{what}: {len(near)} of {len(some)} here; error {sum(abs(w - g) for w, g in near) / sum(w for w, _ in near):.1%}")
    for name in {w for w, *_ in WAYS}:
        mine = [(path, much) for (w, *_), (path, much) in zip(n.legs, n.walked) if WAYS[w][0] == name]
        long = [length([lonlat(*v) for v in path]) * MILE / 1000 for path, _ in mine]
        print(f"   {name}: {sum(long):,.0f} km walked, {sum(l for l, (_, much) in zip(long, mine) if much is None):,.0f} of them on no map")
    for (w, p, q), (path, much) in zip(n.legs, n.walked):
        if much is None:
            print(f"      no map: {WAYS[w][0]} {p[1]:.2f}, {p[0]:.2f} to {q[1]:.2f}, {q[0]:.2f}: {length([p, q]) * MILE / 1000:.0f} km")
    print("wide", Counter(f"{int(s)}x{int(i)}" for s, i in zip(n.strands, n.inches)).most_common(12))
