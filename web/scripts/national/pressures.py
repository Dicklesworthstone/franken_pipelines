"""How high the pressure in each gas line may go, where a public document says.

The figure is a line's maximum allowable operating pressure. No list gives it for every line, but two kinds of document give it for many.
When something goes wrong on a line, its company must tell PHMSA where it was, how wide the pipe is and what the line's limit is, and
PHMSA publishes every report. And now and then a letter or permit of PHMSA's, or an order of FERC's, names it for a whole line: `WHOLE`
holds those.

Each report belongs to the nearest line of its own company. A large pipe has the limit of its company's reports where two that agree
stand on either side of it along the line, or where the two nearest agree and both are near. A report on another company's line never
counts, however close. All other pipe has no published limit here, and the solver holds it to 1,000 lb/in².

Tried on reports left out one at a time, of large pipe with its size given: the others speak for 172 of 335. What they say is within 5% of
what was filed for 81% of those, and 5.1% off on average. 1,000 lb/in² for all of them is 23.5% off.

PHMSA's files name people. Only the columns listed in `READS` are read, and none of those holds a name but the company's.
"""
import csv
import io
import zipfile
from typing import NamedTuple

import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra
from scipy.spatial import cKDTree

from model import USUAL
from names import alike, key
from network import MILE, albers

LARGE = 20  # inches. Smaller pipe differs too much from one branch to the next for one report to speak for another.
REACH = 5 * MILE  # how far from its company's line a report may lie: EIA's drawing is kilometres off in places
NEAR = 100  # miles along the line within which the two nearest reports speak for a pipe that isn't between two
AGREE = 1.05
APART = MILE  # two reports closer than this are of one place, and count as one
STEP = 500  # metres between the points at which a line is looked for


class Whole(NamedTuple):
    psi: int
    number: str  # of the document in the Federal Register, or its docket at FERC
    year: int
    said: str  # by whom
    words: str  # what it says, letter for letter
    inches: int = 0  # the size of the pipe it speaks of, or 0 for all of it
    west: float = 180  # it speaks only of what lies west of this longitude


WHOLE = {
    "ALLIANCE": Whole(1935, "06-6106", 2006, "PHMSA", "operate up to the proposed MAOP of 1935.1 psig"),
    "BISON": Whole(1296, "2023-05286", 2023, "FERC", "to 1,296 psig, the MAOP of its entire natural gas pipeline mainline system"),
    # From Station 410 in Alabama under the Gulf to Station 420, where it comes ashore in Florida.
    "GULFSTREAM MANAGEMENT SERVICES": Whole(2180, "2019-15992", 2019, "PHMSA", "to maintain a MAOP of 2,180 psig downstream of Mile Post 59", 36, -82.5),
    "GOLDEN PASS": Whole(1480, "CP14-518", 2016, "FERC", "operated at a maximum allowable operating pressure (MAOP) of 1,480 psig, which is the same as the MAOP of the existing pipeline"),
    "IROQUOIS": Whole(1440, "E8-14117", 2008, "PHMSA", "of its entire pipeline system in the United States from 1,440 psig"),
    "KERN RIVER": Whole(1333, "2019-26895", 2019, "PHMSA", "allowed to operate at a MAOP of 1,333 pounds per square inch gauge (psig) on the mainline pipeline"),
    "KINDER MORGAN LOUISIANA": Whole(1440, "E7-7414", 2007, "PHMSA", "The pipeline MAOP will be 1,440 psig"),
    "MARITIMES NORTHEAST": Whole(1440, "06-2829", 2006, "PHMSA", "(MAOP) of the mainline system is 1440 pounds per square inch gauge (psig)"),
    "MILLENNIUM": Whole(1200, "2010-10632", 2010, "FERC", "Millennium's mainline system, which operates a 1200 psig"),
    "MOUNTAIN VALLEY": Whole(1480, "CP16-10", 2017, "FERC", "a maximum allowable operating pressure (MAOP) of 1,480 pounds per square inch gauge (psig), extending from Equitrans"),
    # From Montana to Iowa, before it was laid. Seven reports since then give 1,435 to 1,445 there.
    "NORTHERN BORDER": Whole(1435, "PI-81-014", 1981, "PHMSA", "The line is designed to operate at 1435 psig", 42),
    "PORTLAND": Whole(1440, "2011-4708", 2011, "PHMSA", "The pipeline is 24 inches in diameter and has a MAOP of 1,440 psig", 24),
    "ROCKIES EXPRESS": Whole(1480, "06-6105", 2006, "PHMSA", "a maximum allowable operating pressure (MAOP) of 1,480 pounds per square inch gauge"),
    "TRANSCAMERON": Whole(1200, "CP15-551", 2018, "FERC", "a maximum allowable operating pressure (MAOP) of 1,200 pounds per square inch gauge (psig). The 23.4-mile-long lateral"),
}
WHOLE["PNGTS MARITIMES NORTHEAST"] = WHOLE["MARITIMES NORTHEAST"]  # the line they share

READS = {  # what each file calls the columns that are read
    "2010-2026.zip": {"number": "REPORT_NUMBER", "who": "NAME", "lon": "LOCATION_LONGITUDE", "lat": "LOCATION_LATITUDE", "psi": "MOP_PSIG", "inches": "PIPE_DIAMETER", "year": "IYEAR", "part": "SYSTEM_PART_INVOLVED"},
    "2002-2009.zip": {"number": "RPTID", "who": "NAME", "lon": "LONGITUDE", "lat": "LATITUDE", "psi": "MAOP", "inches": "NPS", "year": "IYEAR", "part": "PRTSY_TEXT"},
}


class Report(NamedTuple):
    number: str
    who: str
    at: tuple  # lon, lat
    psi: float
    inches: float  # 0 where none is given
    year: int


def figure(text):
    try:
        return float(text)
    except ValueError:
        return 0.0


def reports(sources):
    """Every report with a place and a limit on a pipeline, or in a compressor or metering station on one."""
    out = []
    for name, columns in READS.items():
        with zipfile.ZipFile(f"{sources}/phmsa-incidents/{name}") as z:
            table = next(n for n in z.namelist() if n.startswith("incident") and n.endswith(".txt"))
            rows = csv.DictReader(io.StringIO(z.read(table).decode("latin-1")), delimiter="\t")
            for row in ({k: (row[c] or "").strip() for k, c in columns.items()} for row in rows):
                lon, lat, psi, part = -abs(figure(row["lon"])), figure(row["lat"]), figure(row["psi"]), row["part"].upper()
                line = "PIPELINE" in part
                if 17 < lat < 72 and -180 < lon < -60 and psi >= 60 and (line or "COMPRESSOR" in part or "REGULATOR" in part):
                    out.append(Report(row["number"], row["who"], (lon, lat), psi, figure(row["inches"]), int(row["year"])))
    return out


def beside(found, links, operator):
    """Where on its own company's lines each report stands: {company: [(report, line, how far along it from 0 to 1)]}."""
    companies, out, points = set(operator), {}, {}
    for i, (o, link) in enumerate(zip(operator, links)):
        xy = np.array([albers(*p[:2]) for p in link[3]])
        gone = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(xy, axis=0).T))])
        at = np.linspace(0, gone[-1], int(gone[-1] // STEP) + 2)
        share = at / gone[-1] if gone[-1] else at
        points.setdefault(o, []).append(np.column_stack([np.interp(at, gone, xy[:, 0]), np.interp(at, gone, xy[:, 1]), np.full(len(at), i), share]))
    points = {o: np.vstack(v) for o, v in points.items()}
    trees = {o: cKDTree(v[:, :2]) for o, v in points.items()}
    for r in found:
        own = key(r.who)
        # A company with lines of its own here is that one and no other: Columbia Gas isn't Columbia Gulf.
        mine = [own] if own in companies else [o for o in companies if alike(r.who, o)]
        near = min(((trees[o].query(albers(*r.at)), o) for o in sorted(mine)), default=None)
        if near and near[0][0] <= REACH:
            (_, i), o = near
            out.setdefault(o, []).append((r, int(points[o][i, 2]), float(points[o][i, 3])))
    return out


def speaks(r, inches):
    """Whether a report is about large pipe. One that gives no size is about the pipe it stands on, unless its limit is one that no
    main line has."""
    return r.inches >= LARGE or (not r.inches and r.psi >= USUAL / 2 and inches >= LARGE)


def spoken_for(far, among, psi, apart):
    """Which report speaks for each place on a company's lines, or -1. `far` is how many miles along the lines each report is from each
    place, and `among` from each other report."""
    places = far.shape[1]
    says = np.full(places, -1)
    nearest = far.argmin(axis=0)
    for i in np.unique(nearest):
        at = np.flatnonzero((nearest == i) & np.isfinite(far[i]))
        others = np.flatnonzero(apart[i])
        if not len(at) or not len(others):
            continue
        there = far[np.ix_(others, at)]
        # The nearest that this place lies between and `i`: going there past the place is no way round.
        beyond = np.where(there + far[i, at] <= AGREE * among[i, others][:, None] + 2, there, np.inf)
        for some, limit in ((beyond, np.inf), (there, NEAR)):
            j = some.argmin(axis=0)
            close, theirs = some[j, np.arange(len(at))], psi[others[j]]
            agree = np.maximum(theirs, psi[i]) <= AGREE * np.minimum(theirs, psi[i])
            says[at[np.isfinite(close) & (close <= limit) & agree]] = i
    return says


def distances(mine, a, b, miles, stands):
    """Miles along a company's own lines from each report to each of its places and to each other report, and the number of each place.
    `stands` is the line that each report stands on, and how far along it."""
    ids = sorted({n for i in mine for n in (a[i], b[i])})
    number = {n: k for k, n in enumerate(ids)}
    pairs = {}  # of several lines between the same two places, the shortest

    def lay(m, n, long):
        if m != n:
            pairs[min(m, n), max(m, n)] = min(max(long, 1e-6), pairs.get((min(m, n), max(m, n)), np.inf))

    for i in mine:
        lay(number[a[i]], number[b[i]], miles[i])
    on = {}
    for r, (i, share) in enumerate(stands, len(ids)):
        lay(r, number[a[i]], miles[i] * share)
        lay(r, number[b[i]], miles[i] * (1 - share))
        for other, theirs in on.setdefault(i, []):
            lay(r, other, miles[i] * abs(share - theirs))
        on[i].append((r, share))
    m, n = np.array(list(pairs)).T
    size = len(ids) + len(stands)
    graph = coo_matrix((list(pairs.values()), (m, n)), shape=(size, size)).tocsr()
    far = dijkstra(graph, directed=False, indices=range(len(ids), size))
    return far[:, : len(ids)], far[:, len(ids) :], number


def asked(on, a, b, miles, inches, operator):
    """For each company with large pipe reported on: its reports, its lines' numbers, and the distances that `spoken_for` needs."""
    lines = {}
    for i, o in enumerate(operator):
        lines.setdefault(o, []).append(i)
    for o in sorted(on):
        own = [(r, i, share) for r, i, share in on[o] if speaks(r, inches[i])]
        if len(own) > 1:
            far, among, number = distances(lines[o], a, b, miles, [(i, share) for _, i, share in own])
            xy = np.array([albers(*r.at) for r, *_ in own])
            apart = np.hypot(*(xy[:, None] - xy[None]).transpose(2, 0, 1)) > APART
            yield o, [r for r, *_ in own], lines[o], far, among, number, apart


def limits(links, a, b, miles, inches, operator, sources):
    """Each line's limit in lb/in², 0 where no document gives one, which document it is, and the documents. A line goes from place `a` to
    place `b`, where a company's lines that the map draws apart are one if gas passes between them."""
    psi, which, documents = np.zeros(len(links), int), np.full(len(links), -1), []
    for o, w in WHOLE.items():
        mine = [i for i in np.flatnonzero(np.asarray(operator) == o) if w.inches in (0, inches[i]) and max(p[0] for p in links[i][3]) < w.west]
        psi[mine], which[mine] = w.psi, len(documents)
        documents.append({"psi": w.psi, "by": w.said, "number": w.number, "year": w.year})
    on = beside(reports(sources), links, operator)
    for o, own, mine, far, among, number, apart in asked(on, a, b, miles, inches, operator):
        mine = np.array([i for i in mine if inches[i] >= LARGE and not psi[i]], int)
        if not len(mine):
            continue
        ends = np.array([[number[a[i]], number[b[i]]] for i in mine]).T
        says = spoken_for((far[:, ends[0]] + far[:, ends[1]]) / 2, among, np.array([r.psi for r in own]), apart)
        for r in np.unique(says[says >= 0]):
            some = mine[says == r]
            psi[some], which[some] = round(own[r].psi), len(documents)
            documents.append({"psi": round(own[r].psi), "by": "", "number": own[r].number, "year": own[r].year})
    return psi, which, documents


def left_out(links, a, b, miles, inches, operator, sources):
    """Every report that gives a size of large pipe beside what the others say of its place: [(company, its limit, theirs or 0)]."""
    out = []
    for o, own, _, _, among, _, apart in asked(beside(reports(sources), links, operator), a, b, miles, inches, operator):
        psi = np.array([r.psi for r in own])
        for i, r in enumerate(own):
            if r.inches < LARGE:
                continue
            rest = np.flatnonzero(apart[i])
            says = spoken_for(among[rest][:, [i]], among[np.ix_(rest, rest)], psi[rest], apart[np.ix_(rest, rest)]) if len(rest) else [-1]
            out.append((o, r.psi, psi[rest[says[0]]] if says[0] >= 0 else 0.0))
    return out
