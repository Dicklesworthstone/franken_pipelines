"""Reads what is reported about the pipelines, from files already on disk. Nothing here downloads anything.

`twin` is the research twin's folder (EIA, PHMSA and Census files) and `sources` holds the compressor stations and terrain
tiles fetched for the national map. Every reader returns plain Python values; `build.py` puts them on the lines.
"""
import csv
import glob
import gzip
import io
import json
import math
import os
import re
import sqlite3
import struct
import zipfile
import zlib
from collections import Counter, defaultdict

import numpy as np
from scipy.spatial import cKDTree

from model import bore
from names import SOLD, key
from network import MILE, albers

YEAR = 2025
# PHMSA's reports are CSV files from this year on.
FIRST = 2017
# Metres a second: the most API RP 14E allows a liquid in steel pipe, 15 feet a second, and 100 miles in a year.
FASTEST, SLOWEST = 15 * 0.3048, 100 * MILE / (365 * 86400)
BARREL = 0.158987294928  # cubic metres
PIPE_SIZES = [4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32, 34, 36, 38, 40, 42, 44, 46, 48, 52, 56, 58]
# Where EIA's border and export points are: the town or terminal's own position, to about a mile. EIA gives only names.
PLACES = {
    "Eastport": (-116.18, 49.0), "Noyes": (-97.2, 49.0), "Sherwood": (-101.63, 49.0), "Sumas": (-122.26, 49.0),
    "Waddington": (-75.2, 44.86), "Port of Morgan": (-107.83, 49.0), "Pittsburg": (-71.5, 45.01), "St. Clair": (-82.49, 42.82),
    "Calais": (-67.28, 45.19), "Babb": (-113.4, 49.0), "Grand Island": (-78.96, 43.02), "Highgate Springs": (-73.1, 45.01),
    "Champlain": (-73.45, 45.0), "Warroad": (-95.35, 49.0), "Massena": (-74.87, 44.98), "Detroit": (-83.1, 42.3),
    "Niagara Falls": (-79.04, 43.17), "Whitlash": (-111.25, 49.0), "Galvan Ranch": (-99.7, 27.6), "Havre": (-109.7, 49.0),
    "Portal": (-102.55, 49.0), "Rio Grande": (-98.82, 26.38), "Brownsville": (-97.4, 25.93), "Presidio": (-104.37, 29.56),
    "San Elizario": (-106.27, 31.58), "Ogilby": (-114.72, 32.72), "Roma": (-99.02, 26.4), "Laredo": (-99.5, 27.5),
    "Hidalgo": (-98.26, 26.1), "El Paso": (-106.45, 31.76), "Rio Bravo": (-98.05, 26.06), "Douglas": (-109.55, 31.34),
    "McAllen": (-98.27, 26.1), "Clint": (-106.23, 31.59), "Calexico": (-115.5, 32.67), "Sasabe": (-111.54, 31.49),
    "Alamo": (-98.11, 26.07), "Eagle Pass": (-100.5, 28.71), "Sault St Marie": (-84.35, 46.5), "Del Rio": (-100.93, 29.33),
    "Nogales": (-110.94, 31.34), "Penitas": (-98.45, 26.23), "Sabine Pass": (-93.87, 29.75), "Corpus Christi": (-97.27, 27.88),
    "Freeport": (-95.31, 28.94), "Cameron": (-93.33, 30.04), "Cameron (Calcasieu Pass)": (-93.34, 29.77), "Plaquemines": (-89.89, 29.6),
    "Cove Point": (-76.41, 38.39), "Elba Island": (-80.99, 32.08), "Fort Lauderdale": (-80.12, 26.09),
    "Otay Mesa": (-116.94, 32.55), "Marysville": (-82.47, 42.91), "Port of Del Bonita": (-112.79, 49.0), "Port Huron": (-82.42, 42.98),
}
DAYS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
# The states whose gas EIA gives by district: its mark for each district, and the counties in it. None stands for all the rest.
# Texas's are the Railroad Commission's list, and the others the maps in the instructions to EIA's Form EIA-23L, which cut Los
# Angeles County in two. All of it is counted with the basin here.
DISTRICTS = {
    "TX": {
        "RTX01": "Atascosa Bandera Bastrop Bell Bexar Blanco Burnet Caldwell Comal Dimmit Edwards Frio Gillespie Gonzales Guadalupe Hays Kendall Kerr Kinney LaSalle Llano Mason Maverick McMullen Medina Milam Real Travis Uvalde ValVerde Williamson Wilson Zavala",
        "RTX02": "Bee Calhoun DeWitt Goliad Jackson Karnes Lavaca LiveOak Refugio Victoria",
        "RTX03": "Austin Brazoria Brazos Burleson Chambers Colorado Fayette FortBend Galveston Grimes Hardin Harris Jasper Jefferson Lee Liberty Madison Matagorda Montgomery Newton Orange Polk SanJacinto Trinity Tyler Walker Waller Washington Wharton",
        "RTX04": "Aransas Brooks Cameron Duval Hidalgo JimHogg JimWells Kenedy Kleberg Nueces SanPatricio Starr Webb Willacy Zapata",
        "RTX05": "Bosque Collin Dallas Delta Ellis Falls Fannin Freestone Henderson Hill Hopkins Hunt Johnson Kaufman Lamar Leon Limestone McLennan Navarro Rains Robertson Rockwall Tarrant VanZandt",
        "RTX06": "Anderson Angelina Bowie Camp Cass Cherokee Franklin Gregg Harrison Houston Marion Morris Nacogdoches Panola RedRiver Rusk Sabine SanAugustine Shelby Smith Titus Upshur Wood",
        "RTX07B": "Brown Callahan Coleman Comanche Coryell Eastland Erath Fisher Hamilton Haskell Hood Jones Lampasas McCulloch Mills Nolan PaloPinto Parker SanSaba Shackelford Somervell Stephens Stonewall Taylor Throckmorton",
        "RTX07C": "Coke Concho Crockett Irion Kimble Menard Reagan Runnels Schleicher Sutton Terrell TomGreen Upton",
        "RTX08": "Andrews Brewster Crane Culberson Ector ElPaso Glasscock Howard Hudspeth JeffDavis Loving Martin Midland Mitchell Pecos Presidio Reeves Sterling Ward Winkler",
        "RTX08A": "Bailey Borden Cochran Cottle Crosby Dawson Dickens Floyd Gaines Garza Hale Hockley Kent King Lamb Lubbock Lynn Motley Scurry Terry Yoakum",
        "RTX09": "Archer Baylor Clay Cooke Denton Foard Grayson Hardeman Jack Knox Montague Wichita Wilbarger Wise Young",
        "RTX10": "Armstrong Briscoe Carson Castro Childress Collingsworth Dallam DeafSmith Donley Gray Hall Hansford Hartley Hemphill Hutchinson Lipscomb Moore Ochiltree Oldham Parmer Potter Randall Roberts Sherman Swisher Wheeler",
    },
    "NM": {"RNMEAST": "Chaves Colfax Curry DeBaca Eddy Guadalupe Harding Lea Lincoln Mora Otero Quay Roosevelt SanMiguel Union", "RNMWEST": None},
    "LA": {
        "RLAN": "Avoyelles Bienville Bossier Caddo Caldwell Catahoula Claiborne Concordia DeSoto EastCarroll Franklin Grant Jackson LaSalle Lincoln Madison Morehouse Natchitoches Ouachita Rapides RedRiver Richland Sabine Tensas Union Vernon Webster WestCarroll Winn",
        "RLASO": None,
    },
    "CA": {"RCAC": "Monterey SanLuisObispo SantaBarbara SantaClara SantaCruz Ventura", "RCAL": "Imperial LosAngeles Orange Riverside SanBernardino SanDiego", "RCAJ": None},
}
SMALL = 100  # a point with no position here may carry up to this much, in million cubic feet: truck and barge loads


def table(archive, member):
    """The rows of one of PHMSA's CSV files, whose header is the fullest of its first lines."""
    with zipfile.ZipFile(archive) as z, z.open(member) as f:
        rows = list(csv.reader(io.TextIOWrapper(f, encoding="utf-8-sig", errors="replace", newline="")))
    head = max(range(4), key=lambda k: sum(1 for c in rows[k] if c))
    return [dict(zip(rows[head], r)) for r in rows[head + 1 :] if any(r)]


def number(text):
    try:
        return float(str(text).replace(",", ""))
    except ValueError:
        return 0.0


def layer_of(commodity):
    c = (commodity or "").lower()
    if "natural gas" in c:
        return "gas"
    if "crude" in c:
        return "crude"
    if "refined" in c:
        return "products"
    if "hvl" in c or "volatile" in c:
        return "hgl"
    return None


def sizes(twin, names):
    """Miles of pipe by nominal diameter that each operator reports in each state (PHMSA annual report, Part H). `names` is
    {state code: name}. Returns {(layer, operator key): {state code: {inches: miles}}}."""
    rows = {}
    gone = sold(YEAR)
    for year in {YEAR} | {year for year, _ in gone.values()}:
        rows[year] = table(f"{twin}/sources/phmsagas_hazardous_liquid_2010_present.zip", f"HL AR {year} Part H.csv")
    then = {year: pipe(liquid, names) for year, liquid in rows.items() if year != YEAR}
    now = pipe(table(f"{twin}/sources/phmsagas_gas_transmission_gathering_2010_present.zip", f"GT AR {YEAR} Part H.csv") + rows[YEAR], names)
    for (layer, seller), (year, buyer) in gone.items():
        handed_back(now, (layer, seller), (layer, buyer), then[year][layer, seller])
    return now


def sold(year):
    """The lines that had changed hands by a year's reports."""
    return {at: (last, buyer) for at, (last, buyer) in SOLD.items() if last < year}


def handed_back(now, seller, buyer, then):
    """Puts sold pipe back under the name it was last reported by, and takes it out of what the buyer reports. What was sold is
    what the seller had `then` and doesn't have now."""
    kept = now.pop(seller, {})
    now[seller] = {state: kept.get(state, Counter()) | then.get(state, Counter()) for state in {*kept, *then}}
    for state, sizes in then.items():
        left = now[buyer].pop(state, Counter()) - (sizes - kept.get(state, Counter()))
        if left:
            now[buyer][state] = left
    if not now[buyer]:
        del now[buyer]


def pipe(rows, names):
    """Part H's rows added up. Pipe in federal waters ("OCS" and the sea it is in) is under ""."""
    code = {name.upper(): c for c, name in names.items()} | {"WASHINGTON DC": "DC"}
    out = defaultdict(lambda: defaultdict(Counter))
    for r in rows:
        layer = layer_of(r["PARTA5COMMODITY"])
        if not layer:
            continue
        where = r["STATE_NAME"].strip().upper()
        for inches in PIPE_SIZES:
            name = {4: "4LESS", 58: "58OVER"}.get(inches, str(inches))
            m = number(r.get(f"PARTHON{name}")) + number(r.get(f"PARTHOFF{name}"))
            if m > 0:
                out[layer, key(r["PARTA2NAMEOFCOMP"])]["" if where.startswith("OCS") else code[where]][inches] += m
    return out


def mark(links):
    """A number that changes if the network's links or their order do."""
    return zlib.crc32(np.round(np.array([q for *_, points in links for q in (points[0][:2], points[-1][:2])]), 5).tobytes())


# Whose list a line's size is from, as lines.bin.gz has it. 0 is a size from what is common all over the country, and 1 one from
# what the company itself reports. SAME is the size that the rest of the same line is listed with, APPROVED the one that FERC approved for a
# line that EIA never drew, and MAPPED the one that OpenStreetMap has for such a line, which its owner's own words bear out.
TEXAS, OFFSHORE, SAME, APPROVED, MAPPED = 2, 3, 4, 5, 6
LISTS = {"TX": TEXAS, "": OFFSHORE, "same": SAME, "FERC": APPROVED, "OSM": MAPPED}


def on_list(known):
    """Which sizes a list gives for the very place."""
    return (known == TEXAS) | (known == OFFSHORE) | (known == APPROVED) | (known == MAPPED)


def listed(layer, links, path=os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national/listed.json.gz")):
    """The real sizes that `laid.py` found for a product's links: the nominal size of each, 0 where no list has it, how many pipes
    run side by side, what they carry together over that many of that size, and whose list they are from."""
    with gzip.open(path) as f:
        said = json.load(f)[layer]
    if (said["links"], said["mark"]) != (len(links), mark(links)):
        raise ValueError(f"listed.json.gz is for another drawing of the {layer} lines. Run laid.py again")
    size, side, over, by = np.zeros(len(links)), np.ones(len(links), int), np.ones(len(links)), np.zeros(len(links), int)
    for i, *q, state in said["sizes"]:
        size[i], side[i], over[i], by[i] = *q, LISTS[state]
    return size, side, over, by


def whole(places):
    """An operator's pipe by size, over every state."""
    return sum(places.values(), Counter())


def barrel_miles(twin, names):
    """What each operator moved of each liquid (PHMSA annual report, Parts C and H): {(layer, operator key): (barrel-miles in the
    year, the pipe they went through as {state code: {inches: miles}}, the year)}. Volume and pipe are from one report, or
    their ratio would mean nothing."""
    archive, filed = f"{twin}/sources/phmsagas_hazardous_liquid_2010_present.zip", defaultdict(dict)
    for year in range(FIRST, YEAR + 1):
        laid = pipe(table(archive, f"HL AR {year} Part H.csv"), names)
        for at, moved in volumes(table(archive, f"HL AR {year} Part A to E.csv")).items():
            if at in laid:
                filed[at][year] = moved, laid[at]
    return chosen(filed, sold(YEAR))


def chosen(filed, gone):
    """The report to take each operator's volume from, of {(layer, operator): {year: (barrel-miles, pipe)}}. After a sale the
    buyer's volume is for the line it bought too, so both sides' come from before it. `gone` is as `sold` gives it."""
    until = {}
    for (layer, seller), (last, buyer) in gone.items():
        for at in ((layer, seller), (layer, buyer)):
            until[at] = min(last, until.get(at, last))
    out = {}
    for at, years in filed.items():
        if at in until:
            years = {year: v for year, v in years.items() if year <= until[at]} or years
        elif YEAR not in years:
            continue
        year = believable(years)
        if year:
            out[at] = *years[year], year
    return out


def believable(years):
    """The latest year whose volume can be right, or None. Some reports give barrels where barrel-miles belong: Kuparuk's volume
    fell 35-fold in 2025 on a line of 37 miles, and Pony Express's 610-fold in 2023 on one of 1,042. Such a year comes out
    slower than any line in use, or under a third of the operator's usual. One that would need its oil to go faster than
    pipe allows is wrong too."""
    each = {}
    for year, (moved, places) in years.items():
        laid = whole(places)
        speed = moved * BARREL / (365 * 86400) / sum(math.pi / 4 * float(bore(inches)) ** 2 * m for inches, m in laid.items())
        if SLOWEST <= speed <= FASTEST:
            each[year] = moved / sum(laid.values())
    usual = np.median(list(each.values())) if each else 0
    return max((year for year, v in each.items() if v > usual / 3), default=None)


def volumes(rows):
    """An operator files one report for each liquid, and every report has a column for each. A few put a liquid's volume in
    another's column. Only the report's own column counts. Where that is empty and another isn't, the operator's figures for
    both are left out, because nothing says which of them the number belongs to."""
    parts = {"Crude": ("crude", "CRUDE"), "Refined": ("products", "RPP"), "HVL": ("hgl", "HVL")}
    own, stray = Counter(), defaultdict(set)
    for r in rows:
        kind = parts.get(re.split(r"\W", r["PARTA5COMMODITY"])[0])
        for layer, part in parts.values():
            moved = number(r.get(f"PARTCON{part}")) + number(r.get(f"PARTCOFF{part}"))
            if kind and moved > 0:
                if layer == kind[0]:
                    own[layer, key(r["PARTA2NAMEOFCOMP"])] += moved
                else:
                    stray[kind[0], key(r["PARTA2NAMEOFCOMP"])].add(layer)
    doubted = {(l, k) for (layer, k), others in stray.items() if not own[layer, k] for l in (layer, *others)}
    return {k: v for k, v in own.items() if v > 0 and k not in doubted}


def stations(sources):
    """The compressor stations in service in the lower 48: name, operator, place, horsepower and units (None if not given), and
    whether an interstate pipeline runs it. One does if the file has it from FERC's Form 2, which only they fill in."""
    out = []
    for path in sorted(glob.glob(f"{sources}/compressors-*.json")):
        with open(path) as f:
            source = json.load(f)
        for r in source["features"]:
            a = r["attributes"]
            if a["STATUS"] != "IN SERVICE" or a["COUNTRY"] != "USA":
                continue
            hp, units = a["CERT_HP"], a["NUM_UNITS"]
            out.append({"name": a["NAME"], "operator": a["OPERATOR"], "key": key(a["OPERATOR"]), "owner": key(a["PIPECO"]), "at": (a["LONGITUDE"], a["LATITUDE"]), "hp": hp if hp and hp > 0 else None, "units": units if units and units > 0 else None, "interstate": bool(re.search(r"FERC F(OR|RO)M 2", a["SOURCE"])), "county": (a["STATE"], a["COUNTY"])})
    return out


class Districts:
    """Which of EIA's production districts a place is in. A place is taken to be in the county of the nearest power plant or
    compressor station, whose counties EIA and the station file give."""

    def __init__(self, twin, stations):
        db = sqlite3.connect(f"file:{twin}/study/Power.sqlite?mode=ro&immutable=1", uri=True)
        known = [((float(x), float(y)), s, c) for s, c, x, y in db.execute("SELECT DISTINCT state, county, longitude, latitude FROM plants WHERE longitude <> '' AND latitude <> ''")]
        known += [(s["at"], *s["county"]) for s in stations]
        plain = lambda name: re.sub(r"[^A-Z]", "", (name or "").upper())
        self.near = {}
        for state, districts in DISTRICTS.items():
            home = {plain(c): d for d, counties in districts.items() if counties for c in counties.split()}
            rest = next((d for d, counties in districts.items() if counties is None), None)
            here = [(albers(*at), d) for at, s, c in known if s == state and plain(c) and (d := home.get(plain(c), rest))]
            if here:
                self.near[state] = cKDTree(np.array([at for at, _ in here])), [d for _, d in here]

    def of(self, state, at):
        """The mark of the district, or "" in a state that EIA doesn't split."""
        if state not in self.near:
            return ""
        tree, names = self.near[state]
        return names[tree.query(albers(*at))[1]]


class States:
    """Which state a point is in, from the Census Bureau's 1:20,000,000 outlines."""

    def __init__(self, twin):
        with zipfile.ZipFile(f"{twin}/baseline/research-twin/sources/cb_2024_us_state_20m.zip") as z:
            shp, dbf = z.read("cb_2024_us_state_20m.shp"), z.read("cb_2024_us_state_20m.dbf")
        count, head, width = struct.unpack("<IHH", dbf[4:12])
        fields, at = [], 1
        for k in range(32, head - 1, 32):
            fields.append((dbf[k : k + 11].split(b"\0")[0].decode(), at, dbf[k + 16]))
            at += dbf[k + 16]
        get = {n: (a, w) for n, a, w in fields}
        text = lambda i, n: dbf[head + i * width + get[n][0] :][: get[n][1]].decode("latin-1").strip()
        self.codes = [text(i, "STUSPS") for i in range(count)]
        self.names = {text(i, "STUSPS"): text(i, "NAME") for i in range(count)}
        self.rings, at = [], 100
        while at < len(shp):
            size = struct.unpack(">i", shp[at + 4 : at + 8])[0] * 2
            body = shp[at + 8 : at + 8 + size]
            parts, points = struct.unpack("<ii", body[36:44])
            starts = [*struct.unpack(f"<{parts}i", body[44 : 44 + 4 * parts]), points]
            xy = np.frombuffer(body, "<f8", points * 2, 44 + 4 * parts).reshape(-1, 2)
            self.rings.append([xy[a:b] for a, b in zip(starts, starts[1:])])
            at += 8 + size

    def of(self, points):
        """The state code of each (lon, lat), or "" outside every state."""
        p = np.asarray(points, float)
        out = np.full(len(p), "", dtype="<U2")
        for code, rings in zip(self.codes, self.rings):
            every = np.concatenate(rings)
            box = np.flatnonzero((p[:, 0] >= every[:, 0].min()) & (p[:, 0] <= every[:, 0].max()) & (p[:, 1] >= every[:, 1].min()) & (p[:, 1] <= every[:, 1].max()))
            inside = np.zeros(len(box), bool)
            x, y = p[box, 0], p[box, 1]
            for ring in rings:
                for (x0, y0), (x1, y1) in zip(ring, ring[1:]):
                    if y0 != y1:
                        inside ^= ((y0 > y) != (y1 > y)) & (x < (x1 - x0) * (y - y0) / (y1 - y0) + x0)
            out[box[inside]] = code
        return out

    def outline(self, code):
        return self.rings[self.codes.index(code)]


class Terrain:
    """Ground height in metres from the zoom-8 terrain tiles, about 600 m to a pixel at the ground."""

    ZOOM = 8

    def __init__(self, sources):
        self.folder, self.tiles = f"{sources}/terrarium/{self.ZOOM}", {}

    def tile(self, x, y):
        if (x, y) not in self.tiles:
            from PIL import Image

            try:
                with Image.open(f"{self.folder}/{x}/{y}.png") as tile:
                    rgb = np.asarray(tile.convert("RGB"), float)
                self.tiles[x, y] = rgb[..., 0] * 256 + rgb[..., 1] + rgb[..., 2] / 256 - 32768
            except FileNotFoundError:
                self.tiles[x, y] = None
        return self.tiles[x, y]

    def height(self, lon, lat):
        """Height between the four nearest pixels, or None where no tile was fetched."""
        s = 2**self.ZOOM * 256
        px = (lon + 180) / 360 * s - 0.5
        py = (1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * s - 0.5
        total = 0.0
        for i, wx in ((math.floor(px), 1 - px % 1), (math.floor(px) + 1, px % 1)):
            for j, wy in ((math.floor(py), 1 - py % 1), (math.floor(py) + 1, py % 1)):
                t = self.tile(i // 256, j // 256)
                if t is None:
                    return None
                total += wx * wy * t[j % 256, i % 256]
        return total


def stores(twin):
    """The country's underground gas stores as PHMSA has them: where each lies, what it holds, and what it gave back and took in
    over the year, in million cubic feet. A field may be several reservoirs, each reported on its own."""
    archive = f"{twin}/sources/phmsagas_underground_natural_gas_storage_2017_present.zip"
    deep = defaultdict(list)
    for r in table(archive, f"UNGS AR {YEAR} Part C.csv"):
        deep[r["REPORT_NUMBER"], r["PARTB_UNGS_FACILITY_NAME"]].append(r)
    out = []
    for r in table(archive, f"UNGS AR {YEAR} Part B.csv"):
        rock = deep[r["REPORT_NUMBER"], r["PARTB_UNGS_FACILITY_NAME"]]
        feet = [number(c[k]) for c in rock for k in ("PARTC_RESERVOIR_MIN_DEPTH_FT", "PARTC_RESERVOIR_MAX_DEPTH_FT") if number(c[k]) > 0]
        since = [int(number(c["PARTC_IN_SERVICE_YEAR"])) for c in rock if number(c["PARTC_IN_SERVICE_YEAR"]) > 1900]
        out.append({
            "name": r["PARTB_UNGS_FACILITY_NAME"].strip(),
            "operator": r["OPERATOR_NAME"].strip(),
            "key": key(r["OPERATOR_NAME"]),
            "state": r["PARTB_LOCATION_STATE_ABBR"],
            "at": (number(r["PARTB_LOCATION_LONGITUDE"]), number(r["PARTB_LOCATION_LATITUDE"])),
            "holds": 1000 * number(r["PARTB_WORKING_GAS_CAPACITY_BCF"]),
            "gave": 1000 * number(r["PARTB_VOL_WTHDRWN_AT_FCLTY_BCF"]),
            "took": 1000 * number(r["PARTB_VOL_INJCTD_AT_FCLTY_BCF"]),
            "rock": sorted({c["PARTC_RESERVOIR_TYPE"].strip() for c in rock if c["PARTC_RESERVOIR_TYPE"].strip()}),
            "feet": (min(feet), max(feet)) if feet else None,
            "since": min(since, default=None),
        })
    return out


class GasYear:
    """The year's gas account for each state, and what crossed the border at each point, in million cubic feet (EIA). Every
    figure can be had for a month of it, numbered from 1, in place of the year."""

    def __init__(self, twin):
        self.series, self.months, self.split = {}, {}, {}
        with zipfile.ZipFile(f"{twin}/baseline/research-twin/sources/NG.zip") as z, z.open("NG.txt") as f:
            for line in f:
                s = json.loads(line)
                if m := re.fullmatch(r"NG\.RNGR20(R\w+)_1\.A", s.get("series_id", "")):
                    # Dry gas made in a district, in billion cubic feet, in the last year EIA gives.
                    self.split[m[1]] = max(((int(y), float(v)) for y, v in s["data"] if v is not None and int(y) <= YEAR), default=(0, 0.0))
                if s.get("units") != "Million Cubic Feet":
                    continue
                if s.get("f") == "A":
                    self.series[s["series_id"]] = s
                elif s.get("f") == "M":
                    self.months[s["series_id"]] = {int(d[4:]): float(v) for d, v in s["data"] if d.startswith(str(YEAR)) and v is not None}
        self.states = sorted({m[1] for i in self.series if (m := re.fullmatch(r"NG\.NA1490_S(\w\w)_2\.A", i))})

    def value(self, series, missing=0.0):
        s = self.series.get(series)
        v = next((v for y, v in s["data"] if y == str(YEAR)), None) if s else None
        return missing if v is None else float(v)

    def of(self, series, month=None):
        """A yearly series, or a month of it. Months EIA leaves out share what the others leave of the year, by their days."""
        year = self.value(series)
        if month is None:
            return year
        given = self.months.get(series[:-1] + "M", {})
        if month in given:
            return given[month]
        days = sum(d for m, d in enumerate(DAYS, 1) if m not in given)
        return max(year - sum(given.values()), 0) * DAYS[month - 1] / days

    def account(self, state, month=None):
        if month is not None:
            return self.monthly(state, month)
        return {
            "production": self.value(f"NG.NA1160_S{state}_2.A"),
            "consumption": self.value(f"NG.NA1490_S{state}_2.A"),
            "power": self.value(f"NG.N3045{state}2.A"),
            "from_storage": self.value(f"NG.N5070{state}2.A"),
            "gave": self.value(f"NG.N5060{state}2.A"),
            "took": self.value(f"NG.N5050{state}2.A"),
            "from_states": self.value(f"NG.NA1260_S{state}_2.A"),
            "from_abroad": self.value(f"NG.NA1290_S{state}_2.A"),
        }

    def monthly(self, state, month):
        """A month's account. EIA gives what homes, shops, factories and power plants used by month, and the rest, burned at
        wells, plants and compressors, only by year. That is taken to follow the state's production, or the days where it has none."""
        got = lambda name, when: self.of(name.format(state), when)
        used = lambda when: sum(got(s, when) for s in ("NG.N3010{}2.A", "NG.N3020{}2.A", "NG.N3035{}2.A", "NG.N3045{}2.A"))
        made, year = got("NG.NA1160_S{}_2.A", month), got("NG.NA1160_S{}_2.A", None)
        fuel = max(got("NG.NA1490_S{}_2.A", None) - used(None), 0)
        gave, took = got("NG.N5060{}2.A", month), got("NG.N5050{}2.A", month)
        return {
            "production": made,
            "consumption": used(month) + fuel * (made / year if year else DAYS[month - 1] / sum(DAYS)),
            "power": got("NG.N3045{}2.A", month),
            "from_storage": gave - took,
            "gave": gave,
            "took": took,
        }

    def stored(self, state, month):
        """Gas in the state's stores that can be drawn, at the end of a month."""
        return self.months.get(f"NG.N5020{state}2.M", {}).get(month)

    def pipeline_fuel(self):
        """Gas burned to move gas through pipelines and local mains, for the whole country."""
        return self.value("NG.N9170US2.A")

    def districts(self, state):
        """The part of a state's gas that each of its districts made, and the year that is from. Nothing where EIA has no split."""
        made = {d: self.split[d] for d in DISTRICTS.get(state, ()) if d in self.split}
        total = sum(v for _, v in made.values())
        return ({d: v / total for d, (_, v) in made.items()}, min(y for y, _ in made.values())) if total else ({}, None)

    def offshore(self, month=None):
        """Gas brought ashore from federal waters of the Gulf."""
        return self.of("NG.N9050FX2.A", month)

    def points(self, month=None):
        """Border and export points: {(name, state, kind): volume}, kind being pipe-in, pipe-out or ship-out. Where EIA gives
        a terminal's shipments only by country, the countries are added up."""
        out, by_country = Counter(), Counter()
        for i, s in self.series.items():
            if not (m := re.match(r"([A-Z][\w .'&()-]+), ([A-Z]{2})\s+(.*), Annual$", s["name"])):
                continue
            town, state, what = m.groups()
            if re.fullmatch(r"Natural Gas Pipeline Imports From (Canada|Mexico)", what, re.I):
                kind = "pipe-in"
            elif re.fullmatch(r"Natural Gas Pipeline Exports to (Canada|Mexico)", what, re.I):
                kind = "pipe-out"
            elif re.fullmatch(r"Liquefied Natural Gas Exports( to All Countries)?", what, re.I):
                kind = "ship-out"
            elif re.fullmatch(r"(Liquefied Natural Gas )?Exports to [\w .]+?( Liquefied Natural Gas)?", what, re.I) and "Liquefied" in what:
                by_country[town, state, "ship-out"] += self.of(i, month)
                continue
            else:
                continue
            if v := self.of(i, month):
                out[town, state, kind] = max(out[town, state, kind], v)
        return {**{k: v for k, v in by_country.items() if v and k not in out}, **out}


def state_flows(twin):
    """Gas carried from state to state in the year: {(from, to): (million cubic feet, year-end capacity in million cubic feet a day)}."""
    db = sqlite3.connect(f"file:{twin}/Scenarios.sqlite?mode=ro&immutable=1", uri=True)
    return {(a, b): (v, c) for a, b, v, c in db.execute("SELECT origin, destination, annual_mmcf, year_end_capacity FROM corridor WHERE year = ?", (YEAR,))}


def capacities(twin):
    """What each pipeline can carry over each state border, the way it can carry more: {(operator key, state, state): million cubic
    feet a day}, the two states in alphabetical order of name. EIA has a row for each line that a company runs there, and what they can
    carry together is their sum."""
    db = sqlite3.connect(f"file:{twin}/Scenarios.sqlite?mode=ro&immutable=1", uri=True)
    ways, out = Counter(), Counter()
    for a, b, p, c in db.execute("SELECT origin, destination, pipeline, mmcfd FROM capacity_inputs WHERE year = ?", (YEAR,)):
        ways[key(p), a, b] += c or 0
    for (name, a, b), c in ways.items():
        pair = name, min(a, b), max(a, b)
        out[pair] = max(out[pair], c)
    return dict(out)


def plants(twin):
    """Gas-fired plants with a position and the gas each burned in the year, in million cubic feet."""
    db = sqlite3.connect(f"file:{twin}/study/Power.sqlite?mode=ro&immutable=1", uri=True)
    return [{"name": n, "state": s, "at": (x, y), "mmcf": g / 1000} for n, s, x, y, g in db.execute("SELECT coalesce(plant_name, name), state, longitude, latitude, gas_mcf FROM sites WHERE year = ? AND gas_mcf > 0 AND latitude IS NOT NULL", (YEAR,))]
