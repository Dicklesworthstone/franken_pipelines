"""Every pipeline in Texas and under federal waters, for the national map seen close up.

    python3 -B web/scripts/national/finer.py SOURCES [OUT]

The national map draws the trunk lines that EIA has. Texas's Railroad Commission lists every pipeline in the state, each with its
operator, product, diameter and route, as the operator filed it, and BSEE and BOEM list those in federal waters. This takes the ones in use and cuts them
into squares, so that a visitor's browser fetches only those in view. Where a listed line and one of the national map's are the same
pipe, it says so: close up the map draws the filed route, with the flow that the solver has for the other.

SOURCES/texas-pipelines and SOURCES/offshore-pipelines hold the services' answers, 1,000 lines to a file. Files that aren't there
are fetched. The contacts' phone numbers, which Texas lists too, are never asked for.

Writes to web/data/national/finer by default:

  {x}.{y}.bin.gz   the lines in a square 100 km wide, in build.py's packing, and the national map's links that they stand in for
  about.json       the squares, the miles of each product, and how many of them are the national map's own lines
"""
import concurrent.futures
import glob
import gzip
import json
import math
import os
import re
import sys
import time
import urllib.parse
import urllib.request
from collections import defaultdict

import numpy as np
from scipy.spatial import cKDTree

import network
from build import Packer, thin
from fit import alone, unpack
from names import alike, key, spoken
from network import MILE

HERE = os.path.dirname(os.path.abspath(__file__))
TEXAS = "https://gis.rrc.texas.gov/server/rest/services/rrc_public/RRC_Public_Viewer_Srvs/MapServer/13"
OFFSHORE = "https://gis.boem.gov/arcgis/rest/services/BOEM_BSEE/{}_Layers/MapServer/2"
TEXAS_ASKS = "OBJECTID,OPERATOR,COMMODITY_DESCRIPTION,SYSTEM_NAME,SUBSYSTEM_NAME,DIAMETER,T4PERMIT,T4PERMIT_MILES,COMMODITY,INTERSTATE,SYSTEM_TYPE,STATUS,COUNTY_FIPS"
OFFSHORE_ASKS = "OBJECTID,SEGMENT_NUM,STATUS_CODE,PPL_SIZE_CODE,PROD_CODE,SDE_COMPANY_DESG,ORIG_ID_NAME,ORIG_BLK_NUM"

PRODUCTS = [*network.LAYERS, "carbon dioxide", "other gas", "ammonia", "hydrogen"]  # finer.ts has them in this order
KINDS = ["transmission", "gathering", "offshore", "federal", "coming"]  # the fourth is the national map's own, where neither list has a line
SIDE = 100_000  # metres along a square's side
UNIT, TOLERANCE = 2, 2.5  # metres to a step of a stored position, and that a line is thinned by: within 4 of its source in all
BESIDE, ALONG = 3000, 1000  # metres within which two lines may be one pipe, and for how far they must run together
STRAY = 35_000  # metres that EIA's drawing of a line may be from the filed route, if both have its name
UPON = 150  # and that one which `added.py` drew on the filed route may be, by how both are thinned and sampled
LONE = 5000  # metres: a stretch of the national map's line this long with no listed one beside it is still drawn
# Lines on EIA's map that were sold, and who has them now, by how their names begin. The lists show the buyer's line beside the
# old owner's in each case, but beside less than a quarter of all it had.
SOLD = {
    ("gas", "CROSSTEX TEXAS"): ["TARGA SOUTHTEX", "MAX MIDSTREAM", "REPUBLIC COAST", "ENLINK"],
    ("gas", "TRANSWESTERN"): ["TRANSWESTERN", "ENERGY TRANSFER"],
    ("gas", "GULF COAST EXPRESS"): ["KINDER MORGAN"],  # which runs it
    ("crude", "PHILLIPS 66"): ["PHILLIPS 66", "ENBRIDGE"],  # Gray Oak
    ("crude", "KOCH"): ["FLINT HILLS"],
    ("hgl", "EPIC"): ["PHILLIPS 66", "EPIC"],
}

# Texas's words for what a line carries.
CARRIES = {
    "NATURAL GAS": "gas", "NATURAL GAS OFFSHORE": "gas", "CRUDE OIL": "crude", "CRUDE FWS": "crude", "CRUDE OIL OFFSHORE": "crude",
    "REFINED LIQUID PRODUCT": "products", "HIGHLY VOLATILE LIQUID": "hgl", "HIGHLY VOLATILE LIQUID (HVL)": "hgl",
    "CARBON DIOXIDE": "carbon dioxide", "OTHER GAS": "other gas", "ANHYDROUS AMMONIA": "ammonia", "HYDROGEN": "hydrogen",
}
# The pipelines people know by name, as Texas lists them. Its other names for systems are codes, or are called after leases, and a
# lease is often called after a person, so none of those is taken.
SYSTEMS = {
    "AGUA BLANCA PIPELINE": "Agua Blanca", "ARBUCKLE II SYSTEM": "Arbuckle II", "BASIN PIPELINE": "Basin", "BLACKCOMB PIPELINE": "Blackcomb", "CACTUS II PIPELINE": "Cactus II", "CACTUS PIPELINE": "Cactus",
    "CENTRAL BASIN PIPELINE SYSTEM": "Central Basin", "CHAPARRAL": "Chaparral", "COLONIAL SYSTEM": "Colonial", "COMANCHE TRAIL PIPELINE": "Comanche Trail", "EAGLE FORD PIPELINE": "Eagle Ford",
    "EPIC CRUDE PIPELINE SYSTEM": "EPIC Crude", "EPIC NGL SYSTEM": "EPIC NGL", "FERC ARBUCKLE EXPRESS": "Arbuckle Express", "GCX": "Gulf Coast Express", "GOLDEN PASS PIPELINE": "Golden Pass", "GRAND PRIX": "Grand Prix",
    "GRAY OAK PIPELINE": "Gray Oak", "KEYSTONE PIPELINE SYSTEM": "Keystone", "MATTERHORN EXPRESS PIPELINE": "Matterhorn Express", "MIDLAND TO SEALY SYSTEM": "Midland to Sealy",
    "PHP": "Permian Highway", "ROADRUNNER": "Roadrunner", "SANDHILLS SYSTEM": "Sand Hills", "SEAWAY": "Seaway", "SEMINOLE": "Seminole", "SHIN OAK": "Shin Oak", "SKELLY-BELVIEU": "Skelly-Belvieu", "SOUTHERN HILLS SYSTEM": "Southern Hills",
    "STERLING LINES PIPELINE SYSTEM": "Sterling", "SUNRISE II PIPELINE": "Sunrise II", "TEXAS EXPRESS PIPELINE SYSTEM": "Texas Express", "WEST TEXAS LPG": "West Texas LPG", "WHISTLER PIPELINE": "Whistler",
    "WINK TO WEBSTER CRUDE SYSTEM": "Wink to Webster",
}
# Texas lists a line as in service from the day it has a permit, and some are years from opening: {permit: (its name, when it opens)}. The dates
# are the owners' own, as of December 2026. Those without one have given none, but the state's construction reports (new-pipeline-construction-reports
# on its site, to 18 September 2026) have work on them starting since then, or no work on them at all, and it has to be told before any begins.
OPENS = {
    "10624": ("Mustang Express", "late 2028"),  # ARM Energy, October 2025: late 2028 or early 2029
    "10648": ("Bay Runner", "late 2026"),  # MPLX's results, 3 November 2026: the fourth quarter
    "10662": ("Trident", "early 2027"),  # Kinder Morgan's results, April 2026: the first quarter
    "10688": ("Traverse", "late 2027"),  # MPLX's results: the second half
    "10723": ("Cayman", ""),  # work from 1 October 2026
    "10730": ("Eiger Express", "mid-2028"),  # MPLX's results
    "10769": ("Hubbard Lateral", ""),  # work on most of it from 1 April 2027
    "10773": ("Pickton Storage", ""),  # work from 15 September 2026
    "10803": ("Texas GulfLink", ""),  # no report
    "10804": ("Western Gateway", "mid-2029"),  # Phillips 66 and Kinder Morgan, April 2026
    "10838": ("Lumberjack", ""),  # no report
}
# BSEE's codes for lines that carry oil or gas, by its own definitions. Left out: cables, umbilicals, casings, and lines for water,
# chemicals, air, tests or service.
PRODUCED = {
    "GAS": "gas", "GASH": "gas", "BLKG": "gas", "BLGH": "gas", "G/C": "gas", "G/CH": "gas", "LIFT": "gas", "SPLY": "gas", "FLG": "gas", "NGER": "gas", "INJ": "gas",
    "OIL": "crude", "OILH": "crude", "BLKO": "crude", "BLOH": "crude", "O/W": "crude", "COND": "crude", "G/O": "crude", "G/OH": "crude", "NGL": "hgl",
}
# A size that BSEE gives as a whole number is nominal: below 14 inches the pipe itself is wider. These are the outside diameters of ASME
# B36.10, 7, 9 and 11 inches from its older editions. It has no 13 inches, which stays as it is.
ACROSS = {1: 1.32, 2: 2.38, 3: 3.5, 4: 4.5, 5: 5.56, 6: 6.63, 7: 7.63, 8: 8.63, 9: 9.63, 10: 10.75, 11: 11.75, 12: 12.75}
BUSINESS = re.compile(r"\b(L\.?\s?L\.?C|L\.?\s?C|L\.?\s?P|INC|INCORPORATED|CO|CORP\w*|COMPANY|LTD|LLP|GP|TRUSTS?|PARTNERS\w*|PIPE\w*|GAS|OIL|ENERGY|PETROLEUM|RESOURCES|OPERAT\w*|OPER|CITY|TOWN|DIV|DIVISION|DISTRICT|UTILIT\w*|MIDSTREAM|SERVICES?|PRODUCTION|EXPLORATION|TERMINAL|FACILITIES|OFFSHORE)\b")
# A company named after a person, as a list of surnames has it: "HUGHES, DAN A. COMPANY, L.P."
NAMESAKE = re.compile(r"^([A-Z]+), ?([A-Z][A-Z. ]*?) +((?:COMPANY|OPERATING|OPER|OIL|NATURAL|EXPLORATIONS?|PRODUCTIONS?|INC|CO|CORP)\b.*)$")
# Names that would read as a person's own without what follows them: "ROBERT C. BROWER, LLC", "J T MORGAN, INC."
PERSONAL = re.compile(r"^(HARPER HEFTE|[A-Z]+\.? [A-Z]\.? [A-Z]{3,})$")
KEPT = {"INC": "Inc", "LLC": "LLC", "CORP": "Corp", "CO": "Co"}
FORMS = re.compile(r"[ ,]+(INCORPORATED|LTD\.?|LLP|GP|LIMIT|LT|L|COM|L\.? ?[CP]\.?)$")
# What the lists shorten, in full.
WHOLE = {
    "AMER": "AMERICA", "BRD": "BOARD", "COND": "CONDENSATE", "CONN": "CONNECTOR", "DEPT": "DEPARTMENT", "DEV": "DEVELOPMENT", "DEVELOPMT": "DEVELOPMENT", "DIV": "DIVISION", "EXPL": "EXPLORATION", "FLD": "FIELD", "GATH": "GATHERING",
    "GLFCOAST": "GULF COAST", "HLDNGS": "HOLDINGS", "INDUST": "INDUSTRIES", "INTRSTATE": "INTERSTATE", "MGMT": "MANAGEMENT", "MIDSTRM": "MIDSTREAM", "MKTG": "MARKETING", "OPER": "OPERATING", "OPRTNG": "OPERATING",
    "PRNSHP": "PARTNERSHIP", "PROD": "PRODUCTION", "REF": "REFINING", "RES": "RESOURCES", "SER": "SERVICES", "SERV": "SERVICES", "SVC": "SERVICES", "TRANSP": "TRANSPORTATION", "TRM": "TERMINAL",
}
# The last word of a name that the lists cut off, by how it begins.
ENDS = ["OPERATIONS", "OPERATING", "PRODUCTION", "TRANSMISSION", "GATHERING", "PARTNERS", "CALIFORNIA", "ORLEANS", "PIPELINE", "COMPANY", "RESOURCES", "SERVICES", "EXPLORATION"]
INITIALS = set(
    "AES AMP AWP BASF BHP BKM BKV BMP BNSF BPX BRP BSR BZG CCNG CCS CGP CLR COPC CP CPS DBM DC DCOR DFW DKM E&P EMG EOG EPL EQV ETX FBE FCPP GCMP GOM GS GTG GWM HEP HGN HRB HVE HW IACX IMTT ITC ITX JGE JLV JM JV KD KM KZ LBC LDC "
    "LLOG LLOX LPC LPG MBX MDC MHM MLP MPH NEC NG NLA NRG NZ PDEH PFC PNG RFE RRP RTX RW SCM SFPP SM SMC SOGC STX TBC TBM TEP TGNR TPC TTC TXPH UOG UOSI UPP USG VCG VMH VTX WES WGSI WMO WNR WPX WR WRD WTG WTP WTR XXI IV VI VII VIII".split()
)


def asked(url, **query):
    query = {"f": "json", **query}
    for wait in (0, 3, 10, 30):
        time.sleep(wait)
        try:
            request = urllib.request.Request(url + "/query?" + urllib.parse.urlencode(query), headers={"User-Agent": "pipeline-map-research/1.0", "Accept-Encoding": "gzip"})
            with urllib.request.urlopen(request, timeout=90) as answer:
                body = answer.read()
                if answer.headers.get("Content-Encoding") == "gzip":
                    body = gzip.decompress(body)
            found = json.loads(body)
            if "error" in found:
                raise OSError(found["error"])
            return found, body
        except (OSError, ValueError) as e:
            last = e
    raise last


def fetch(sources):
    """The two services' lines, for the files that aren't there yet."""
    jobs = []
    for folder, name, url, fields in (("texas-pipelines", "", TEXAS, TEXAS_ASKS), ("offshore-pipelines", "GOA-", OFFSHORE.format("GOA"), OFFSHORE_ASKS), ("offshore-pipelines", "POC-", OFFSHORE.format("POC"), OFFSHORE_ASKS)):
        if glob.glob(f"{sources}/{folder}/{name}*.json.gz"):
            continue
        os.makedirs(f"{sources}/{folder}", exist_ok=True)
        ids = sorted(asked(url, where="1=1", returnIdsOnly="true")[0]["objectIds"])
        for i in range(0, len(ids), 1000):
            some = ids[i : i + 1000]
            jobs.append((f"{sources}/{folder}/{name}{i:06d}.json.gz", url, {"where": f"OBJECTID>={some[0]} AND OBJECTID<={some[-1]}", "outFields": fields, "outSR": 4326, "geometryPrecision": 6}, len(some)))

    def get(job):
        path, url, query, count = job
        found, body = asked(url, **query)
        if len(found["features"]) != count:
            raise ValueError(f"{path}: {len(found['features'])} lines of {count}")
        with open(path, "wb") as f:
            f.write(gzip.compress(body, 9, mtime=0))

    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        list(pool.map(get, jobs))


def albers(lon, lat):
    """network.albers for whole arrays."""
    t = network.N * (np.radians(lon) - network.LON0)
    rho = network.R * np.sqrt(np.maximum(0, network.C - 2 * network.N * np.sin(np.radians(lat)))) / network.N
    return np.column_stack([rho * np.sin(t), network.RHO0 - rho * np.cos(t)])


def called(operator):
    """An operator's name as a person would write it, or none where it is a person's own."""
    name = " ".join((operator or "").replace("OPERATINGLLC", "OPERATING LLC").replace("PIPELINELLC", "PIPELINE LLC").replace(")L.P.", ") L.P.").split())
    if not name or "," in name and not BUSINESS.search(name.upper()):
        return ""
    # Both lists cut a long name off, Texas's at 32 letters and BSEE's at 30. The word that was cut is finished, or left out.
    if len(operator.rstrip()) >= (30 if len(operator) <= 30 else 32) and (m := re.search(r"([ ,(]+)([A-Z]{2,})$", name)):
        whole = [w for w in ENDS if w.startswith(m[2]) and w != m[2]]
        if whole and len(m[2]) > 3:
            name = name[: m.start(2)] + whole[0]
        elif m[2] in ("IN", "LL", "CO", "COMP", "COMPA", "COMPAN", "IT"):
            name = name[: m.start()]
    name = re.sub(r"[ ,(]+(I|IN|LL|L\.|L\.L|L\.L\.)$", "", name) if len(operator.rstrip()) == 30 else name
    name = re.sub(r",? ?\bTHE$", "", name.rstrip(" ,&("))
    m = NAMESAKE.match(name)
    if m:
        first, junior = re.subn(r"\s+JR\.?$", "", m[2])
        name = f"{first} {m[1]}{' Jr.' if junior else ''} {m[3]}"
        name = re.sub(r"\bCOMPANY\b.*$", "CO", name)
    while FORMS.search(name):
        name = FORMS.sub("", name)
    name = re.sub(r"\bP/L\b", "PIPELINE", re.sub(r"(?<=\w\w\w)&(?=\w\w\w)", " & ", re.sub(r",(?=\S)", ", ", name)))
    name = re.sub(r"\b[A-Z]+\b(\.?)", lambda m: WHOLE.get(m[0].rstrip("."), m[0]), name)
    name = spoken(name.rstrip(" ,&"), short=True)
    if PERSONAL.match(name.upper()) and not BUSINESS.search(name.upper()) or m and m[3].startswith("INC"):
        form = re.search(r"\b(INC|LLC|CORP|CO)\b", operator.replace("L.L.C", "LLC"))
        if not form:
            return ""
        name += " " + KEPT[form[1]]
    name = re.sub(r"[A-Za-z&]+", lambda m: m[0].upper() if m[0].upper() in INITIALS else m[0], name).replace("Co2", "CO2")
    return name + ")" * (name.count("(") - name.count(")"))


def texan(a):
    """What Texas's record of a line says: (operator, system, product, kind, inches across, the same), or why it is left out. One that isn't open
    yet has when it will be after those."""
    if a["STATUS"] != "In Service":
        return "not in service"
    product = CARRIES.get((a["COMMODITY"] or "").strip())
    if not product:
        return "carries no oil or gas"
    kind = "gathering" if "Gathering" in a["SYSTEM_TYPE"] else "transmission"
    system = SYSTEMS.get(" ".join((a["SYSTEM_NAME"] or "").split()), "") if kind == "transmission" else ""
    size = hundredths(float(a["DIAMETER"] or 0))
    if later := OPENS.get((a.get("T4PERMIT") or "").strip()):
        return called(a["OPERATOR"]), later[0], PRODUCTS.index(product), KINDS.index("coming"), size, size, later[1]
    return called(a["OPERATOR"]), system, PRODUCTS.index(product), KINDS.index(kind), size, size


def is_open(row):
    return KINDS[row[3]] != "coming"


def hundredths(inches):
    """To two places, halves up: `round` makes 8 5/8 inches 8.62, and the lists that give two places say 8.63."""
    return math.floor(inches * 100 + 0.5) / 100


def across(code):
    """The inches across a pipe that BSEE calls "06", "010" or "08 5/8"."""
    whole, _, part = code.strip().partition(" ")
    if part:
        over, under = part.split("/")
        return hundredths(float(whole) + int(over) / int(under))
    return ACROSS.get(float(whole), float(whole))


def offshore(a):
    """The same from BSEE's record."""
    if a["STATUS_CODE"] != "ACT":
        return "not in service"
    product = PRODUCED.get(a["PROD_CODE"])
    if not product:
        return "carries no oil or gas"
    sizes = [across(s) for s in (a["PPL_SIZE_CODE"] or "0").split("-")]
    return called(a["SDE_COMPANY_DESG"]), "", PRODUCTS.index(product), KINDS.index("offshore"), min(sizes), max(sizes)


def page(path, reads):
    """One file's lines: [(what `reads` says, points in metres)] for those in use, and the miles left out by reason."""
    paths, says = [], []
    with gzip.open(path) as f:
        for feature in json.load(f)["features"]:
            said = reads(feature["attributes"])
            for p in (feature.get("geometry") or {}).get("paths") or []:
                if len(p) > 1:
                    paths.append(p)
                    says.append(said)
    points = np.array([q[:2] for p in paths for q in p])
    points, at = albers(points[:, 0], points[:, 1]), 0
    found, left = [], defaultdict(float)
    for p, said in zip(paths, says):
        line = points[at : at + len(p)]
        at += len(p)
        if isinstance(said, str):
            left[said] += miles(line)
        else:
            found.append((said, line))
    return found, dict(left)


def records(sources, folder, reads):
    """The paths of each kind of line in use, {what `reads` says: [points in metres]}, and the miles left out by reason."""
    found, left = defaultdict(list), defaultdict(float)
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        for lines, out in pool.map(page, paths := sorted(glob.glob(f"{sources}/{folder}/*.json.gz")), [reads] * len(paths), chunksize=8):
            for said, line in lines:
                found[said].append(line)
            for reason, v in out.items():
                left[reason] += v
    return found, dict(left)


def miles(line):
    return float(np.hypot(*np.diff(line, axis=0).T).sum()) / MILE


def joined(paths):
    """Paths of one kind of line, end to end where just two of them meet. One listed twice is taken once."""
    corner = lambda q: (round(q[0]), round(q[1]))
    kept, seen, ends = [], set(), defaultdict(list)
    for p in paths:
        a, b = corner(p[0]), corner(p[-1])
        same = (min(a, b), max(a, b), len(p), round(miles(p) * 100))
        if same in seen:
            continue
        seen.add(same)
        ends[a].append((len(kept), 0))
        ends[b].append((len(kept), 1))
        kept.append(p)
    used, out = [False] * len(kept), []
    for i, p in enumerate(kept):
        if used[i]:
            continue
        used[i] = True
        chain = [p]
        for tail in (True, False):
            end = corner(p[-1] if tail else p[0])
            while len(ends[end]) == 2:
                further = [(j, side) for j, side in ends[end] if not used[j]]
                if len(further) != 1:
                    break
                (j, side), = further
                used[j] = True
                q = kept[j] if (side == 0) == tail else kept[j][::-1]
                chain.insert(len(chain) if tail else 0, q)
                end = corner(q[-1] if tail else q[0])
        out.append(np.concatenate([c if k == 0 else c[1:] for k, c in enumerate(chain)]))
    return out


def sampled(lines, step):
    """Points every `step` metres along each line, the first half a step from its start: where, which way the line runs there, which line it
    is, and how far along it. A line shorter than half a step gets none."""
    points, starts = np.concatenate(lines), np.concatenate([[0], np.cumsum([len(p) for p in lines])])
    lengths = np.hypot(*np.diff(points, axis=0).T)
    lengths[starts[1:-1] - 1] = 0
    along = np.concatenate([[0], np.cumsum(lengths)])
    begins = along[starts[:-1]]
    many = np.maximum(np.ceil((along[starts[1:] - 1] - begins) / step - 0.5), 0).astype(int)
    at = np.repeat(begins, many) + step * (np.arange(many.sum()) - np.repeat(np.cumsum(many) - many, many) + 0.5)
    k = np.searchsorted(along, at, "right") - 1
    way = (points[k + 1] - points[k]) / lengths[k][:, None]
    line = np.searchsorted(starts, k, "right") - 1
    return points[k] + way * (at - along[k])[:, None], way, line, at - along[starts[line]]


def beside(tree, way, points, along):
    """For each point, which of the tree's points is the nearest whose line runs the same way, or -1, and how far off it is."""
    if not len(points):
        return np.zeros(0, np.int64), np.zeros(0)
    far, at = tree.query(points, k=min(24, tree.n), distance_upper_bound=BESIDE, workers=3)
    far, at = far.reshape(len(points), -1), at.reshape(len(points), -1)
    there = np.isfinite(far)
    at = np.where(there, at, 0)
    there &= np.abs(np.einsum("ijk,ik->ij", way[at], along)) > 0.9
    # To the side of it, and not ahead or behind, where a line has ended or not yet begun.
    ahead = np.abs(np.einsum("ijk,ik->ij", tree.data[at] - points[:, None], along))
    there &= ahead < 200 + 0.45 * np.where(there, far, 0)
    first, rows = there.argmax(1), np.arange(len(points))
    found = there[rows, first]
    return np.where(found, at[rows, first], -1), np.where(found, far[rows, first], np.inf)


class Twins:
    """Which listed lines are the national map's own, on the routes their operators filed.

    EIA's lines stand a few hundred metres from the listed ones and often carry a former owner's name. So a company's lines are
    taken to be run now by whoever has a name like its own, by whoever is known to have bought them, and by whoever has a line
    beside a quarter of all it has where the list applies. `covered` says which of the national map's lines are there.

    A line with a name of its own on both, `called` on the national map and among `systems` in the list, is the line of that name and no
    other, however far off EIA drew it. If it is one of `added`, it was drawn on its filed route, and where the list has nothing just there,
    as in the next state, it isn't the list's."""

    def __init__(self, shapes, links, companies, covered, lines, operators, product="", called=(), systems=(), added=()):
        self.lines, links = lines, np.asarray(links)
        names, company = np.unique(np.asarray(companies), return_inverse=True)
        runners, operator = np.unique(np.asarray(operators), return_inverse=True)
        points, way, on, along = sampled(shapes, 200)
        theirs, their_way, their_on, their_along = sampled(lines, 200)
        whose, by = company[on], operator[their_on]
        near, _ = beside(cKDTree(theirs), their_way, points, way)
        count = np.zeros((len(runners), len(names)))
        np.add.at(count, (by[near[near >= 0]], whose[near >= 0]), 1)
        has = np.bincount(whose, np.asarray(covered)[on], len(names))
        same = np.array([[alike(name, runner) for name in names] for runner in runners])
        # A stranger has to have far more beside a company's lines than any namesake of the company has.
        self.runs = same | (count >= 0.25 * np.maximum(np.maximum(has, count.sum(0)), 1)) & (count >= 3 * (count * same).max(0))
        for c, name in enumerate(names):
            sold = tuple(q for (p, old), new in SOLD.items() if p == product and name.upper().startswith(old) for q in new)
            self.runs[:, c] |= [bool(sold) and runner.upper().startswith(sold) for runner in runners]
        self.runs[runners == ""] = False
        self.count, self.has, self.names, self.runners = count, has, names, runners
        # Company by company, the listed lines beside its own, and its own beside those.
        twin = np.zeros(len(points), bool)
        start = np.searchsorted(on, np.arange(len(shapes) + 1))
        link, off, spot = np.full(len(theirs), -1), np.full(len(theirs), np.inf), np.full(len(theirs), -1)
        named = sorted(set(called) & set(systems) - {""})
        ours_called = np.asarray(called)[on] if named else np.full(len(on), "")
        theirs_called = np.asarray(systems)[their_on] if named else np.full(len(their_on), "")
        for name in named:
            mine, others = np.flatnonzero(ours_called == name), np.flatnonzero(theirs_called == name)
            back = cKDTree(theirs[others]).query(points[mine])[0]
            twin[mine] = back < (UPON if name in added else STRAY)
            far, at = cKDTree(points[mine]).query(theirs[others])
            # A branch that EIA left out is nearest to where it leaves the line, and the farther along it the less the two are one.
            its = (far < STRAY) & (far <= 1.5 * back[at] + 2000)
            link[others[its]], off[others[its]], spot[others[its]] = links[on[mine[at[its]]]], far[its], mine[at[its]] - start[on[mine[at[its]]]]
        ours_free, theirs_free = ~np.isin(ours_called, named), ~np.isin(theirs_called, named)
        for c in np.flatnonzero(self.runs.any(0)):
            mine, others = np.flatnonzero((whose == c) & ours_free), np.flatnonzero(self.runs[by, c] & theirs_free)
            if not len(mine) or not len(others):
                continue
            twin[mine] = beside(cKDTree(theirs[others]), their_way[others], points[mine], way[mine])[0] >= 0
            at, far = beside(cKDTree(points[mine]), way[mine], theirs[others], their_way[others])
            closer = far < off[others]
            its = mine[at[closer]]
            link[others[closer]], off[others[closer]], spot[others[closer]] = links[on[its]], far[closer], its - start[on[its]]
        # A line of the national map's gives way where a listed one runs with it. Any long stretch of it with none, such as the rest of
        # one that leaves the state, is carried over as it is.
        edges = start
        self.hidden, self.rest, self.lost = [], [], 0.0
        for i in np.unique(on[twin]):
            a, b = edges[i], edges[i + 1]
            with_one = steady(twin[a:b], LONE / 200) if (b - a) * 200 > LONE else np.array([twin[a:b].mean() >= 0.6])
            if not with_one.any():
                continue
            self.hidden.append(int(links[i]))
            alone = [p for one, p in cut(shapes[i], with_one, along[a:b]) if not one] if not with_one.all() else []
            self.rest += [(int(links[i]), p) for p in alone]
            self.lost += (~twin[a:b]).sum() * 200 / MILE - sum(map(miles, alone))
        # The link beside each listed line, for as long as that has given way.
        link[~np.isin(link, self.hidden)] = -1
        edges = np.searchsorted(their_on, np.arange(len(lines) + 1))
        # For `laid.py`: which sample of our line each of theirs stands beside, where each of their lines begins, and how many samples ours have.
        self.spot, self.first, self.samples = spot, edges, np.diff(start)
        self.of = {i: (link[a:b], their_along[a:b]) for i, (a, b) in enumerate(zip(edges, edges[1:])) if b > a and (link[a:b] >= 0).any()}

    def parts(self, i):
        """A listed line as [(the national map's link that it is, or -1, its points)], cut where that changes."""
        line = self.lines[i]
        if i not in self.of:
            return [(-1, line)]
        link, far = self.of[i]
        return [(int(k), p) for k, p in cut(line, steady(link, ALONG / 200), far)]


def cut(line, values, far):
    """A line cut where `values` changes, as [(the value there, its points)]. `far` is how far along the line each value was taken."""
    cuts = np.flatnonzero(np.diff(values)) + 1
    if not len(cuts):
        return [(values[0], line)]
    along = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
    ends = [0.0, *((far[cuts - 1] + far[cuts]) / 2), along[-1]]
    out = []
    for low, high, k in zip(ends, ends[1:], [0, *cuts]):
        corner = [np.array([np.interp(v, along, line[:, 0]), np.interp(v, along, line[:, 1])]) for v in (low, high)]
        out.append((values[k], np.vstack([corner[0], line[(along > low) & (along < high)], corner[1]])))
    return out


def steady(values, least):
    """`values` with each run shorter than `least` given the value before it, or after it at the start."""
    values = values.copy()
    edges = [0, *(np.flatnonzero(np.diff(values)) + 1), len(values)]
    runs = list(zip(edges, edges[1:]))
    long = [q for q in runs if q[1] - q[0] >= least]
    if not long:
        kinds, count = np.unique(values, return_counts=True)
        values[:] = kinds[count.argmax()]
        return values
    values[: long[0][0]] = values[long[0][0]]
    for a, b in runs:
        if a > long[0][0] and b - a < least:
            values[a:b] = values[a - 1]
    return values


def squares(kept, hidden, ours):
    """Lines, as `packed` takes them, cut to the squares they run through: {(x, y): (lines, the national map's links that give way there)}."""
    lines = defaultdict(list)
    for r, link, line in kept:
        middle = np.floor((line[1:] + line[:-1]) / 2 / SIDE).astype(int)
        edges = np.flatnonzero(np.any(np.diff(middle, axis=0), axis=1)) + 1
        for a, b in zip([0, *edges], [*edges, len(middle)]):
            lines[tuple(middle[a].tolist())].append((r, link, line[a : b + 1]))
    # The links that give way in each square: those of them that run through it.
    gone = defaultdict(set)
    for shapes, links, _ in ours.values():
        for shape, link in zip(shapes, links):
            if link in hidden:
                for square in np.unique(np.floor(sampled([shape], min(1000, miles(shape) * MILE))[0] / SIDE).astype(int), axis=0):
                    gone[tuple(square.tolist())].add(link)
    return {at: (some, gone[at]) for at, some in sorted(lines.items())}


def packed(lines, rows, hidden, unit, path, more=()):
    """Writes lines, [(index of its row, the national map's link or -1, points)], with only the rows they use, and `more` in the head."""
    lines = sorted(lines, key=lambda q: (q[0], *q[2][0]))
    used = sorted({q[0] for q in lines})
    place = {r: i for i, r in enumerate(used)}
    steps = np.concatenate([np.zeros((0, 2)), *(np.round(p / unit) for *_, p in lines)]).astype(np.int64)
    p = Packer()
    p.add("row", "H", [place[q[0]] for q in lines])
    p.add("link", "I", [q[1] + 1 for q in lines])
    p.add("count", "H", [len(q[2]) for q in lines])
    p.add("x", "i", steps[:, 0], 1)
    p.add("y", "i", steps[:, 1], 1)
    p.add("hidden", "I", sorted(hidden), 1)
    return p.write(path, {"unit": unit, "lines": len(lines), "rows": [rows[r] for r in used], **dict(more)})


def emptied(folder, tiles, unit, more=()):
    """Empties the squares that had lines before and have none now. A page that was opened before the change still asks for them."""
    for path in sorted(glob.glob(f"{folder}/*.bin.gz")):
        if [int(v) for v in os.path.basename(path)[: -len(".bin.gz")].split(".")] not in tiles:
            packed([], [], [], unit, path, more)


def national(data):
    """The national map's lines as it draws them: {product: ([points], [link], [(company, inches, state)])}."""
    head, a = alone(*unpack(f"{data}/lines.bin.gz")[:2])
    with open(f"{data}/facts.json") as f:
        companies = [c["name"] for c in json.load(f)["companies"]]
    nodes, inner = a["nodes"].reshape(-1, 2) * float(head["unit"]), a["inner"].reshape(-1, 2) * float(head["unit"])
    out = {p: ([], [], []) for p in PRODUCTS}
    for i, (s, e) in enumerate(zip(a["a"], a["b"])):
        shape = np.vstack([nodes[s], inner[a["istart"][i] : a["istart"][i + 1]], nodes[e]])
        if np.any(shape[0] != shape[-1]):
            out[PRODUCTS[a["layer"][i]]][0].append(shape)
            out[PRODUCTS[a["layer"][i]]][1].append(i)
            out[PRODUCTS[a["layer"][i]]][2].append((companies[a["company"][i]], int(a["inches"][i]), head["states"][a["state"][i]]))
    return out


def names(data):
    """The national map's links that are known by a name, as `laid.py` found them on the drawing: {link: name}."""
    head = alone(*unpack(f"{data}/lines.bin.gz")[:2])[0]
    cut = head["cut"]  # each link that a compressor station cut off a gas line, by the one it was part of
    with gzip.open(f"{data}/listed.json.gz") as f:
        said = json.load(f)
    whole, named = head["gas"] - len(cut), dict(said["gas"]["called"])
    ends = [i for i, _ in head["drawn"][1:]] + [whole]
    out = {i: named[one + i - at] for (at, one), end in zip(head["drawn"], ends) for i in range(at, end) if one + i - at in named}
    out.update({whole + i: out[of] for i, of in enumerate(cut) if of in out})
    first = head["gas"]
    for layer in network.LAYERS[1:]:
        out.update({first + i: name for i, name in said[layer]["called"]})
        first += said[layer]["links"]
    return out


def added(data):
    """The names of the lines that `added.py` drew on their filed routes, since EIA never drew them."""
    with open(f"{data}/facts.json") as f:
        return {line["name"] for line in json.load(f)["added"]}


def missing(shape, listed):
    """Where a line that `added.py` drew on listed routes runs on none of them, as under a river between what one state's list has and what is
    mapped in the next: [the piece that is missing, from the end of one listed line to the start of the other]. None if no part is listed."""
    def dense(line):
        along = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
        at = np.union1d(np.linspace(0, along[-1], int(along[-1] / 25) + 2), along)
        return np.column_stack([np.interp(at, along, line[:, k]) for k in (0, 1)])

    if not listed:
        return None
    points, theirs = dense(shape), np.concatenate([dense(line) for line in listed])
    off, at = cKDTree(theirs).query(points)
    bare = off > UPON
    if bare.all():
        return None
    edges = np.flatnonzero(np.diff(np.concatenate([[0], bare.astype(int), [0]])))
    out = []
    for a, b in zip(edges[::2], edges[1::2]):
        before, after = ([theirs[at[a - 1]]] if a else []), ([theirs[at[b]]] if b < len(points) else [])
        out.append(np.array(thin(np.array([*before, *points[a:b], *after]), TOLERANCE)))
    return out


def stubs(shapes, links, gone, rest):
    """The links too short for a sample to fall on them, which give way with the lines they join: {link}. `gone` has those that do already,
    and `rest` the pieces of those that are carried over: what joins one of these is still needed."""
    ends = [(tuple(s[0].tolist()), tuple(s[-1].tolist())) for s in shapes]
    needed = {tuple(line[k].tolist()) for line in rest for k in (0, -1)}
    meet = defaultdict(list)
    for i, pair in enumerate(ends):
        for end in pair:
            meet[end].append(i)
    short = {i for i, s in enumerate(shapes) if miles(s) * MILE <= 100 and links[i] not in gone}
    out = set()
    while short:
        # A run of them goes as one.
        run, todo, beside_it = set(), [short.pop()], set()
        while todo:
            i = todo.pop()
            run.add(i)
            for j in {j for end in ends[i] for j in meet[end]} - run:
                if j in short:
                    short.discard(j)
                    todo.append(j)
                elif j not in todo:
                    beside_it.add(links[j])
        if beside_it and beside_it <= gone and not any(end in needed for i in run for end in ends[i]):
            out |= {links[i] for i in run}
    return out


def main(sources, data):
    fetch(sources)
    ours, called, drawn = national(data), names(data), added(data)
    about = {"retrieved": "2026-12-26", "side": SIDE, "tiles": [], "sources": {}}
    rows, kept, hidden, rest = [], [], set(), defaultdict(list)
    for folder, reads, state in (("texas-pipelines", texan, "TX"), ("offshore-pipelines", offshore, "")):
        found, left = records(sources, folder, reads)
        tally = {p: {"miles": 0.0, "repeated": 0.0, "ours": 0.0} for p in PRODUCTS}
        chains = {row: joined(paths) for row, paths in found.items()}
        for row, paths in found.items():
            whole = sum(map(miles, paths))
            if not is_open(row):
                left["not open yet"] = left.get("not open yet", 0) + sum(map(miles, chains[row]))
                rows.append(row)
                kept += [(len(rows) - 1, -1, np.array(thin(line, TOLERANCE))) for line in chains[row]]
                continue
            tally[PRODUCTS[row[2]]]["miles"] += whole
            tally[PRODUCTS[row[2]]]["repeated"] += whole - sum(map(miles, chains[row]))
        for p, product in enumerate(PRODUCTS):
            some = [(row, line) for row, lines in chains.items() if row[2] == p and is_open(row) for line in lines]
            if not some:
                continue
            shapes, links, owners = ours[product]
            twins = Twins(shapes, links, [q[0] for q in owners], [q[2] == state for q in owners], [line for _, line in some], [row[0] for row, _ in some], product,
                          [called.get(i, "") for i in links], [row[1] for row, _ in some], drawn) if shapes else None
            if twins:
                hidden.update(twins.hidden)
                rest[product] += [line for _, line in twins.rest]
                for link, line in twins.rest:
                    name, inches, _ = owners[links.index(link)]
                    rows.append((name, "", p, KINDS.index("federal"), inches, inches))
                    kept.append((len(rows) - 1, link, line))
                print(f"{folder}: {len(twins.hidden)} {product} links give way, {sum(miles(q) for _, q in twins.rest):.0f} miles of them are carried over, and {twins.lost:.0f} in short stretches are not", flush=True)
            place, before = {}, len(kept)
            for i, (row, line) in enumerate(some):
                if row not in place:
                    place[row] = len(rows)
                    rows.append(row)
                for link, part in twins.parts(i) if twins else [(-1, line)]:
                    tally[product]["ours"] += miles(part) if link >= 0 else 0
                    kept.append((place[row], link, np.array(thin(part, TOLERANCE))))
            filed = defaultdict(list)
            for _, link, line in kept[before:]:
                if called.get(link) in drawn:
                    filed[called[link]].append(line)
            # One that was drawn on its filed route, and is so short that no sample of it lay beside that.
            hidden.update(link for shape, link in zip(shapes, links) if called.get(link) in drawn and missing(shape, filed[called[link]]) == [])
            hidden.update(stubs(shapes, links, hidden, rest[product]))
        about["sources"][folder] = {"left": {k: round(v, 3) for k, v in left.items()}, "products": {p: {k: round(v, 3) for k, v in t.items()} for p, t in tally.items() if t["miles"]}}
        print(folder, json.dumps(about["sources"][folder]), flush=True)
    out = f"{data}/finer"
    os.makedirs(out, exist_ok=True)
    size = 0
    for (x, y), (lines, gone) in squares(kept, hidden, ours).items():
        size += packed(lines, rows, gone, UNIT, f"{out}/{x}.{y}.bin.gz")
        about["tiles"].append([x, y])
    with open(f"{out}/about.json", "w") as f:
        json.dump(about, f, separators=(",", ":"))
    print(f"{len(kept)} lines, {sum(len(q[2]) for q in kept)} corners, {sum(miles(q[2]) for q in kept):.0f} miles in {len(about['tiles'])} squares, {size:,} bytes; {len(hidden)} of the national map's links give way")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "../../data/national"))
