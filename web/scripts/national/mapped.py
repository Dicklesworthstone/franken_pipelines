"""The other states' pipelines as OpenStreetMap's volunteers have mapped them, for the national map seen close up.

    python3 -B web/scripts/national/mapped.py TWIN SOURCES [DATA]

finer.py has every pipeline in Texas and under federal waters, from lists that their operators file. No other state gives out such a
list under terms that let it be used here. OpenStreetMap's volunteers have mapped some 180,000 miles in those states, from the markers
that stand over every pipeline and from the air. This takes the lines that carry oil, gas or what is made of them, cuts them to the
states other than Texas and their waters, and writes them in finer.py's squares. Where one is a line of the national map's, it takes
that one's place close up, with the flow that the solver has for it.

OpenStreetMap comes under the Open Database License, which asks for credit and that anything adapted from it stays open under the same
terms. So the squares lie apart from the rest, and each says so inside. `added.py` puts four gas lines in Louisiana, which no public list has,
on the national map from the same answers, and the files made with those say so too. The solver uses nothing else of OpenStreetMap's.

SOURCES/osm-pipelines-us holds the Overpass service's answers for man_made=pipeline, with an index of what was asked, when, and each
file's hash. Writes to web/data/openstreetmap/close by default:

  {x}.{y}.bin.gz   the lines in a square 100 km wide, in finer.py's packing
  about.json       the squares, the miles of each product, and what was left out and why
"""
import glob
import gzip
import json
import os
import re
import sys
from collections import defaultdict

import numpy as np
from PIL import Image, ImageDraw
from scipy.spatial import cKDTree

import added
import facts
import finer
from build import thin
from finer import KINDS, PRODUCTS, SIDE, TOLERANCE, UNIT, Twins, albers, called, cut, hundredths, joined, miles, national, packed, sampled, steady
from fit import unpack
from network import CREDIT

HERE = os.path.dirname(os.path.abspath(__file__))
CREDIT = {**CREDIT, "source": "https://www.openstreetmap.org"}
CARRIES = {
    "gas": "gas natural_gas methane", "crude": "oil crude crude_oil petroleum", "products": "fuel jet_fuel kerosene diesel gasoline",
    "hgl": "ngl lpg y-grade ethane ethylene propane propylene butane isobutane pentane natural_gasoline", "carbon dioxide": "carbon_dioxide co2",
    "other gas": "nitrogen", "ammonia": "ammonia", "hydrogen": "hydrogen",
}
CARRIES = {word: product for product, words in CARRIES.items() for word in words.split()}
# "Hydrocarbons" may be anything, but these companies' lines of that kind are known: they carry fuels.
FUELS = re.compile(r"Kinder Morgan|Buckeye|West Shore")
UNBUILT = ("disused", "abandoned", "proposed", "construction", "removed", "demolished", "razed", "planned")
INSIDE = {"facility", "distribution", "penstock", "headrace", "tailrace", "irrigation", "disused", "no"}
SHORT = 500  # metres: a line shorter than this that nobody calls a transmission or gathering line is piping at a plant or a well
# What volunteers mistyped, or put in the wrong field.
MENDED = {
    "Embridge": "Enbridge", "Pipelien": "Pipeline", "Pileline": "Pipeline", "Energiew": "Energies", "Pudget": "Puget", "Transcontinantal": "Transcontinental",
    "Transmision": "Transmission", "Operaing": "Operating", "Commision": "Commission", "Managment": "Management", "Mangament": "Management", "Suppy": "Supply",
    "Intrastale": "Intrastate", "Operator=": "", "Upper michigan": "Upper Michigan", "William’s": "Williams", "CenturyLink Processing": "EnLink Processing",
    "Montomery": "Montgomery", "Montogomery": "Montgomery", "Penscola": "Pensacola", "Wala Wala": "Walla Walla", "Baton Rogue": "Baton Rouge", "ColumbusLine": "Columbus Line",
    "2rd Loop": "3rd Loop", "2th Loop": "4th Loop",
}
# Initials that come out as words.
INITIALS = {"Aecc", "Bge", "Faa", "Nipsco", "Peco", "Tpco", "Ucar"}
# A name that a line is known by has one of these in it. The rest say from where to where a stretch runs, or are a valve's or a station's.
A_NAME = re.compile(r"pipe ?line|main ?line|\bline\b|system|transmission|lateral|loop|express|header|mariner", re.I)
NO_NAME = re.compile(r"[=\-]>|\||\bvalve|\bMLV|\bstation\b|discharge|constraint|^(high.pressure )?(natural |fuel )?(gas )?(pipe)?line$", re.I)
# The lines that `added.py` drew on the filed routes and on the ones here. Mountain Valley's is a county's.
ON_THEM = {*added.LINES, *(name for name, r in added.ELSEWHERE.items() if all(p == added.TEXAN or isinstance(p, int) for p in r.pieces))}
KNOWN = 25  # miles that lines of one name must have in all for the name to be used. Shorter ones may be called after a landowner
CELL = 500  # metres to a cell of the map of the states
COAST = 5556  # metres, three nautical miles: how far out a state's waters go
# Metres from a filed line of the same product within which a mapped one is the same pipe, and for how far they must run together. Of what is
# mapped beside the filed lines, 500 km lies within 30 m of one, and beyond 40 m it is 1 km for every metre more, as chance neighbours are.
ONE, TOGETHER = 30, 100
SOUND = 20_000  # metres, for the waters between New York, New Jersey and New England, which are the states' own


def across(text):
    """The least and most inches across that a volunteer gave, or 0, 0. OpenStreetMap's own unit is the millimetre."""
    sizes = []
    for part in re.split(r"[;,/]| - ", text or ""):
        m = re.fullmatch(r"\s*(\d+(?:\.\d+)?)\s*(\"|''|”|″|in|inch|inches|mm|)\.?\s*", part)
        if not m:
            return 0, 0
        v = float(m[1])
        sizes.append(v / 25.4 if m[2] == "mm" or not m[2] and v > 60 else v)
    # No line on land here is over 56 inches.
    return (hundredths(min(sizes)), hundredths(max(sizes))) if sizes and 1 <= min(sizes) and max(sizes) <= 56 else (0, 0)


def mended(text):
    for wrong, right in MENDED.items():
        text = text.replace(wrong, right)
    return " ".join(text.split())


def title(name):
    """The name that a line is known by, or none."""
    name = mended(name)
    return name if A_NAME.search(name) and not NO_NAME.search(name) else ""


def reads(tags):
    """What a way's tags say: (operator, name, product, kind, least and most inches across), or why it is left out."""
    if any(tags.get(k) == "yes" for k in UNBUILT) or tags.get("status") in UNBUILT or "end_date" in tags:
        return "not in use"
    holds = re.split(r"[;,]", tags.get("substance", "").lower())[0].strip()
    operator = tags.get("operator", "")
    product = "products" if holds == "hydrocarbons" and FUELS.search(operator) else CARRIES.get(holds)
    if not product:
        return "carries something else" if holds else "doesn't say what it carries"
    if tags.get("usage") in INSIDE:
        return "inside a plant or a town"
    kind = "gathering" if tags.get("usage") in ("gathering", "flowline") else "transmission"
    return runner(operator), title(tags.get("name", "")), PRODUCTS.index(product), KINDS.index(kind), *across(tags.get("diameter"))


def runner(operator):
    """An operator's name without its legal form. Of several, the first."""
    # Mended last, since some are all in capitals until then.
    name = mended(called(operator.split(";")[0]))
    if name in INITIALS:
        return name.upper()
    # Someone gave a stretch of a line here, and not whose it is.
    if NO_NAME.search(name):
        return ""
    return re.sub(r",? (L\.?L\.?C|L\.?P|Inc|Incorporated|Corp|Corporation|Co|Company|Ltd|Limited)\.?$", "", re.sub(r",? (L\.?L\.?C|L\.?P|Inc)\.?$", "", name)).strip(" ,")


class Where:
    """Which places are in a state other than Texas, or in its waters."""

    def __init__(self, twin):
        states = facts.States(twin)
        rings = {code: [np.array([finer.network.albers(*p) for p in ring]) for ring in states.outline(code)] for code in states.codes if code not in ("AK", "HI", "PR")}
        every = np.concatenate([p for some in rings.values() for p in some])
        self.low = every.min(0) - 60_000
        wide, high = (np.ceil((every.max(0) + 60_000 - self.low) / CELL)).astype(int).tolist()
        land, coast, sound = (Image.new("L", (wide, high)) for _ in range(3))
        cells = lambda p: [tuple(q) for q in ((p - self.low) / CELL).tolist()]
        for code, some in rings.items():
            for p in some:
                if code == "TX":
                    continue
                ImageDraw.Draw(land).polygon(cells(p), fill=1)
                ImageDraw.Draw(coast).line(cells(p), fill=1, width=round(2 * COAST / CELL), joint="curve")
                if code in ("NY", "NJ", "CT", "RI", "MA", "NH", "ME"):
                    ImageDraw.Draw(sound).line(cells(p), fill=1, width=round(2 * SOUND / CELL), joint="curve")
        texas = Image.new("L", (wide, high))
        for p in rings["TX"]:
            ImageDraw.Draw(texas).polygon(cells(p), fill=1)
        self.texas = np.array(texas, bool)
        self.near = (np.array(land, bool) | np.array(coast, bool)) & ~self.texas
        self.sound = np.array(sound, bool) & ~self.texas

    def of(self, points, wet=False):
        """Whether each point is there. `wet` says that the line is known to lie under water."""
        at = np.floor((points - self.low) / CELL).astype(int)
        inside = ((at >= 0) & (at < self.near.shape[::-1])).all(1)
        out = np.zeros(len(points), bool)
        x, y = at[inside].T
        out[inside] = self.near[y, x] | (self.sound[y, x] if wet else False)
        return out


def ways(sources):
    """Each way once: (its tags, its points in degrees). And when the data is from."""
    seen, as_of = {}, []
    for path in sorted(glob.glob(f"{sources}/osm-pipelines-us/*.json.gz")):
        with gzip.open(path) as f:
            said = json.load(f)
        as_of.append(said["osm3s"]["timestamp_osm_base"])
        for way in said["elements"]:
            points = [(p["lon"], p["lat"]) for p in way.get("geometry") or [] if p]
            if len(points) > 1:
                seen[way["id"]] = way.get("tags", {}), points
    return list(seen.values()), min(as_of)


def there(lines, where, wet):
    """The parts of lines that lie in the states or their waters."""
    out = []
    points, _, on, along = sampled(lines, CELL / 2)
    inside = where.of(points, wet)
    first = np.searchsorted(on, np.arange(len(lines) + 1))
    for i, line in enumerate(lines):
        a, b = first[i], first[i + 1]
        here = inside[a:b] if b > a else where.of(line[:1], wet)
        if here.all():
            out.append(line)
        elif here.any():
            out += [p for one, p in cut(line, here, along[a:b]) if one]
    return out


class Filed:
    """What the filed lists draw near the mapped lines. Those lists go on where the states' edges, as they are drawn here, have ended: Texas's to
    the middle of a river and the federal one up to the shore. A pipe that is mapped there as well would be drawn twice."""

    STEP = 25

    def __init__(self, filed, mapped):
        """`filed` is [(product, whether the line carries a link's gas, its points)] and `mapped` is {product: [points]}."""
        self.trees = {}
        for product, lines in mapped.items():
            here = cKDTree(np.concatenate([*lines, sampled(lines, 1000)[0]]))
            some = [(linked, line) for p, linked, line in filed if p == product and len(line) > 1]
            if not some:
                continue
            # Every corner of a filed line, and a point for each kilometre between, to leave out the hundred thousands that are far away.
            points, _, on, _ = sampled([line for _, line in some], 1000)
            ends = np.repeat(np.arange(len(some)), [len(line) for _, line in some])
            near = np.isfinite(here.query(np.concatenate([points, *(line for _, line in some)]), distance_upper_bound=1100)[0])
            some = [some[i] for i in np.unique(np.concatenate([on, ends])[near])]
            if some:
                points, way, on, _ = sampled([line for _, line in some], self.STEP)
                self.trees[product] = cKDTree(points), way, np.array([linked for linked, _ in some], bool)[on]

    def bare(self, product, linked, line):
        """The parts of a mapped line that no filed one draws. One that carries a link's gas gives way only to one that carries some too."""
        if product not in self.trees:
            return [line]
        tree, way, gas = self.trees[product]
        points, along, _, far = sampled([line], self.STEP)
        if len(points) < TOGETHER / self.STEP:
            return [line]
        off, at = tree.query(points, k=min(12, tree.n), distance_upper_bound=np.hypot(ONE, self.STEP / 2))
        off, at = off.reshape(len(points), -1), at.reshape(len(points), -1)
        there, at = np.isfinite(off), np.where(np.isfinite(off), at, 0)
        # At a sharper angle than this one crosses the other, and is out of its reach within TOGETHER.
        there &= (np.abs(np.einsum("ijk,ik->ij", way[at], along)) > 0.8) & (gas[at] | (not linked))
        twice = steady(there.any(1), TOGETHER // self.STEP)
        return [p for one, p in cut(line, twice, far) if not one]


def main(twin, sources, data=os.path.join(HERE, "../../data")):
    taken, as_of = ways(sources)
    where, found, left = Where(twin), defaultdict(list), defaultdict(float)
    for tags, points in taken:
        line, said = albers(*np.array(points).T), reads(tags)
        alaska = points[0][0] < -141 and points[0][1] > 54
        if isinstance(said, str):
            left[said] += miles(line) if alaska or where.of(line[len(line) // 2 :][:1])[0] else 0
        else:
            found[said, alaska, tags.get("location") == "underwater" or "seamark:type" in tags, tags.get("usage") is None].append(line)
    rows = defaultdict(list)
    for (row, alaska, wet, unsaid), paths in found.items():
        for line in joined(paths) if alaska else there(joined(paths), where, wet):
            if unsaid and miles(line) * finer.MILE < SHORT:
                left["inside a plant or a town"] += miles(line)
            else:
                rows[row].append(line)
    # A name is given where it is a pipeline's, and not where it may be a landowner's.
    long = defaultdict(float)
    for row, lines in rows.items():
        long[row[1]] += sum(map(miles, lines))
    lines = defaultdict(list)
    for row, some in rows.items():
        lines[(row[0], row[1] if long[row[1]] >= KNOWN else "", *row[2:])] += some
    # What the filed lists have drawn already: the links that gave way, and the lines that took the place of each that `added.py` drew on them.
    filed, given, rest, lists = defaultdict(list), set(), [], []
    drawn = {link: name for link, name in finer.names(f"{data}/national").items() if name in ON_THEM}
    for path in glob.glob(f"{data}/national/finer/*.bin.gz"):
        head, a = unpack(path)[:2]
        given.update(a["hidden"].tolist())
        ends, points = np.cumsum(a["count"].astype(int)), np.column_stack([a["x"], a["y"]]) * float(head["unit"])
        for row, link, n, end in zip(a["row"].tolist(), a["link"].astype(int).tolist(), a["count"].tolist(), ends):
            if link - 1 in drawn:
                filed[drawn[link - 1]].append(points[end - n : end])
            lists.append((head["rows"][row][2], link > 0, points[end - n : end]))
            if head["rows"][row][3] == KINDS.index("federal"):
                rest.append(points[end - n : end])
    ours, about = national(f"{data}/national"), {**CREDIT, "as_of": as_of[:10], "side": SIDE, "tiles": [], "products": {}, "left": {k: round(v) for k, v in sorted(left.items())}}
    out, kept, hidden, again = [], [], set(), 0.0
    already = Filed(lists, {p: some for p in range(len(PRODUCTS)) if (some := [line for row, those in lines.items() if row[2] == p for line in those])})
    for p, product in enumerate(PRODUCTS):
        some = [(row, line) for row, those in lines.items() if row[2] == p for line in those]
        if not some:
            continue
        before = len(kept)
        # A line that already gives way to a list, or that lies where the lists are, isn't looked for here.
        free = [i for i, (link, owner) in enumerate(zip(*ours[product][1:])) if link not in given and owner[2] != "TX"]
        shapes, links, owners = ([part[i] for i in free] for part in ours[product])
        twins = Twins(shapes, links, [q[0] for q in owners], [q[2] != "" for q in owners], [line for _, line in some], [row[0] for row, _ in some], product) if shapes else None
        if twins:
            hidden.update(twins.hidden)
            for link, line in twins.rest:
                name, inches, _ = owners[links.index(link)]
                out.append((name, "", p, KINDS.index("federal"), inches, inches))
                kept.append((len(out) - 1, link, line))
        place, tally = {}, {"miles": 0.0, "ours": 0.0, "sized": 0.0}
        for i, (row, line) in enumerate(some):
            if row not in place:
                place[row] = len(out)
                out.append(row)
            for link, whole in twins.parts(i) if twins else [(-1, line)]:
                parts = already.bare(p, link >= 0, whole)
                again += miles(whole) - sum(map(miles, parts))
                for part in parts:
                    tally["miles"] += miles(part)
                    tally["sized"] += miles(part) if row[5] else 0
                    tally["ours"] += miles(part) if link >= 0 else 0
                    kept.append((place[row], link, np.array(thin(part, TOLERANCE))))
        for _, link, line in kept[before:]:
            if link in drawn:
                filed[drawn[link]].append(line)
        for shape, link, (name, inches, _) in zip(*ours[product]):
            bare = finer.missing(shape, filed[drawn[link]]) if link in drawn else None
            if bare is None:
                continue
            if link not in given:
                hidden.add(link)
            for line in bare:
                out.append((name, "", p, KINDS.index("federal"), inches, inches))
                kept.append((len(out) - 1, link, line))
                print(f"{name}: {miles(line):.2f} miles that no list has are carried over", flush=True)
        hidden.update(finer.stubs(*ours[product][:2], given | hidden, rest + [line for _, line in (twins.rest if twins else ())]) - given)
        about["products"][product] = {k: round(v) for k, v in tally.items()}
        print(product, about["products"][product], f"{len(twins.hidden) if twins else 0} of the national map's lines give way", flush=True)
    folder = f"{data}/openstreetmap/close"
    os.makedirs(folder, exist_ok=True)
    size = 0
    for (x, y), (those, gone) in finer.squares(kept, hidden, ours).items():
        size += packed(those, out, gone, UNIT, f"{folder}/{x}.{y}.bin.gz", {**CREDIT, "as_of": as_of[:10]})
        about["tiles"].append([x, y])
    finer.emptied(folder, about["tiles"], UNIT, {**CREDIT, "as_of": as_of[:10]})
    with open(f"{folder}/about.json", "w") as f:
        json.dump(about, f, separators=(",", ":"), ensure_ascii=False)
    print(json.dumps(about["left"]), f"and {again:,.0f} miles that the filed lists draw")
    print(f"{len(kept)} lines, {sum(miles(q[2]) for q in kept):,.0f} miles in {len(about['tiles'])} squares, {size:,} bytes; {len(hidden)} of the national map's lines give way")


if __name__ == "__main__":
    main(*sys.argv[1:4])
