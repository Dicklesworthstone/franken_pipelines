"""Shares the crude oil out over the lines of the map, for 2025 and each of its months, and gives each line the pipe that its company files.

    python3 crude.py TWIN SOURCES      rewrites web/data/national/crude.bin.gz, after join.py has put in Canada's lines

Every barrel starts where it is pumped or landed and ends where it is refined or shipped abroad, and takes the cheapest way between. A mile of
line costs 1 when the line is empty and more as it fills, `CROWD` being how friction in a full line grows, so oil leaves a busy line for a
longer way round before the line is full, and no line carries more than it can. Nothing here knows what any line really carried.

What goes in, by month:
  oil pumped       EIA, by state. Texas's counties from the Railroad Commission's reports, North Dakota's from the state's, and New Mexico's,
                   Wyoming's, Utah's, Montana's and Colorado's as the Interior Department's leases lie. Elsewhere it starts at the ends of the
                   lines drawn in the state, more of it at the wider ones.
  from Canada      EIA's list of every cargo, with the refinery that bought it. What Ontario and Quebec take through Michigan is from
                   Statistics Canada.
  from overseas    EIA, by district. It lands at whichever port of the district has most use for it.
  refined          EIA, by refining district, shared between its refineries by what each can distil.
  shipped abroad   EIA, by district, from whichever port is cheapest to reach.
  by rail          EIA, from district to district.
  into store       EIA, by district, and at Cushing.

Held out, and never used to size a pipe, place oil or set a cost: EIA's count of oil piped between districts, the companies' own barrel-miles
and the Canada Energy Regulator's measured flows. `compared` sets the answer beside them.

Canada's oil is kept apart from the rest, because both go both ways between the Midwest and the Gulf, and because most of it is heavy: a refinery built for
light oil can't take it instead. Where EIA's list doesn't know the refinery, it knows the state. What it has so in Oklahoma, Illinois and Texas is as
much as the Gulf's refineries say they had from abroad by pipe, less what they bought by name, so it goes on to the Gulf. So does what the Midwest's
refineries bought by name and didn't refine. Elsewhere it is anyone's from there on.

The first answer was compared with what is held out, and then mended, so what `compared` says now isn't a blind test; `FIRST` keeps what it said before. It
sent hardly any oil from Texas up to the Midwest, mostly because oil could hop from hub to hub through the counties' own ties for nothing. Since then
those ties go one way; Canada's heavy oil goes on to the Gulf, as above; the Bakken's own lines take none of Canada's; the oil landed in the Rockies is held
to EIA's figure; what ships bring isn't counted again on the lines; and a few lines that were drawn apart or not at all are joined as their companies file them.
"""
import calendar
import csv
import glob
import gzip
import io
import json
import math
import os
import re
import sqlite3
import subprocess
import sys
import zipfile
from collections import Counter, defaultdict

import numpy as np
from scipy.optimize import linprog
from scipy.sparse import coo_array

import facts
import fit
import model
import network
from build import Packer

YEAR = 2025
DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national")
DAYS = [calendar.monthrange(YEAR, m)[1] for m in range(1, 13)]
MILE, BARREL = network.MILE, 0.158987294928
US, CANADA = 0, 1  # the two kinds of oil

# How cost grows as a line fills: friction in a full pipe goes as about the 1.75th power of its flow.
CROWD = 1.75
STEPS = (0.2, 0.4, 0.55, 0.7, 0.8, 0.88, 0.94, 1.0)
# A mile that no drawing has, in miles of line. It may be a smaller line, or a truck.
OFF = 1.5
# What it costs to go by rail, road or sea instead, in miles of line. Only oil with no room or no way left does.
OTHER = 10000.0
GATHER, REFINE, TIE = 150, 45, 12  # how far oil is fetched to a hub or a refinery, a refinery from its hub, and a loose end from the next line, km

# Where lines meet at tanks: name, longitude, latitude, how far about it a line that ends counts as there, km, and one that passes, if not `BY`.
BY = 15
HUBS = {
    "Cushing": (-96.76, 35.95, 25), "Patoka": (-89.07, 38.79, 15), "Wood River": (-90.10, 38.84, 20), "Chicago": (-87.85, 41.58, 45),
    "Flanagan": (-88.86, 40.88, 25, 25), "Superior": (-92.06, 46.68, 25), "Clearbrook": (-95.41, 47.69, 15), "Twin Cities": (-93.03, 44.77, 25),
    "Gretna": (-97.53, 49.00, 10), "Cromer": (-101.24, 49.74, 15), "Hardisty": (-111.31, 52.68, 15), "Edmonton": (-113.53, 53.50, 25),
    "Regina": (-104.60, 50.47, 25), "Guernsey": (-104.69, 42.23, 20), "Casper": (-106.37, 42.86, 15), "Baker": (-104.45, 46.38, 12),
    "Platteville": (-104.62, 40.20, 30), "Midland": (-102.05, 31.98, 25), "Colorado City": (-100.85, 32.50, 20), "Crane": (-102.30, 31.33, 25),
    "Wink": (-103.20, 31.80, 25), "Jal": (-103.18, 32.10, 12), "Hobbs": (-103.14, 32.70, 20), "Slaughter": (-102.45, 33.41, 15),
    "Wichita Falls": (-98.45, 33.92, 15), "Corsicana": (-96.45, 31.97, 25), "Longview": (-94.85, 32.50, 20), "Beaumont": (-94.00, 29.98, 20),
    "Houston": (-95.12, 29.62, 45), "Sealy": (-96.06, 29.78, 12), "Freeport": (-95.45, 28.98, 30), "Corpus Christi": (-97.45, 27.85, 35),
    "Gardendale": (-99.22, 28.52, 15), "Lake Charles": (-93.32, 30.16, 15), "St. James": (-90.86, 30.01, 12), "Baton Rouge": (-91.20, 30.48, 12),
    "Clovelly": (-90.27, 29.56, 15), "Houma": (-90.69, 29.62, 12), "Norco": (-90.41, 30.00, 12), "Lima": (-84.11, 40.72, 15),
    "Toledo": (-83.50, 41.65, 20), "Stockbridge": (-84.24, 42.50, 15), "Sarnia": (-82.45, 42.90, 15), "Montreal": (-73.70, 45.60, 25),
    "Billings": (-108.60, 45.75, 25), "Salt Lake City": (-111.92, 40.82, 20), "Rangely": (-108.85, 40.11, 12), "McPherson": (-97.68, 38.34, 15),
    "El Dorado, KS": (-96.88, 37.80, 15), "Ponca City": (-97.08, 36.68, 12), "Borger": (-101.36, 35.69, 15), "Tioga": (-102.90, 48.35, 25),
    "Johnsons Corner": (-102.95, 47.90, 25), "Trenton": (-103.85, 48.05, 20), "Steele City": (-97.00, 40.02, 12), "Prudhoe Bay": (-148.62, 70.26, 15),
    "Kern County": (-119.45, 35.25, 40), "Los Angeles": (-118.25, 33.84, 20), "Anacortes": (-122.58, 48.48, 15), "Ferndale": (-122.66, 48.86, 15),
    "Burnaby": (-122.95, 49.28, 20), "Nanticoke": (-80.02, 43.25, 50), "San Francisco Bay": (-122.18, 38.00, 40),
}
# Lines that pass a hub and don't stop.
PASSING = {(45, "Hardisty"), (90, "Flanagan"), (185, "Flanagan"), (185, "Wood River"), (23, "Corsicana"), (23, "Longview"), (181, "Longview"), (202, "Houston"), (49, "Regina")}
# Where a line is narrower for a part of its way: {line: ((up to which part of it, inches), ...)}.
WIDTHS = {218: ((0.15, 20), (0.75, 30), (1.0, 20)), 219: ((0.35, 16), (1.0, 30))}
# Lines that one company files as meeting, and the map draws apart: Gray Oak's from West Texas splits for Ingleside and for Sweeny.
MEET = ((218, 219),)
# Lines that gather the Bakken's oil and take it away. What they carry is pumped along them, and none of it is Canada's.
OURS = {14, 15, 16, 17, 70, 121, 122, 123, 124, 125, 126, 127, 128, 185, 186, 187, 188, 189, 190}
# Seaports where oil is landed or shipped abroad, by district.
PORTS = {3: ("Corpus Christi", "Houston", "Beaumont", "Freeport", "Lake Charles", "Clovelly", "St. James"), 5: ("Los Angeles", "San Francisco Bay", "Anacortes", "Ferndale")}
# The most that a port can load on ships, thousands of barrels a day, where the Energy Department says it: the Strategic Petroleum Reserve's brochure, 2026.
LOADS = {"Freeport": 480, "Beaumont": 1440}

# What each drawn line is, by its number in the federal drawing: which way it runs (1 as it is drawn, -1 against that, 0 either way), the pipes its
# company files with FERC, inches, and a name on the map to know it by. The way is the order of the places in those filings. A line that isn't here
# is a short one: oil may take it either way, and its pipe is what the map has.
FILED = {
    1: (-1, (20,), "LSr"), 2: (-1, (), "Buffalo"), 3: (1, (26,), "Chicap"), 4: (1, (18, 26, 36, 48), "Lakehead"), 5: (1, (34,), "Lakehead"),
    6: (1, (24,), "Lakehead"), 7: (-1, (30,), "Lakehead"), 8: (-1, (36,), "Lakehead"), 9: (-1, (18, 26, 36, 48), "Mainline"), 10: (-1, (30,), "Mainline"),
    11: (1, (22,), "Ozark"), 12: (0, (18,), "Mustang"), 13: (-1, (), "Nanticoke"), 14: (1, (12,), "North Dakota"), 15: (1, (), "North Dakota"), 17: (1, (16,), "North Dakota"),
    18: (1, (42,), "Southern Access"), 19: (-1, (36, 24), "Spearhead"), 21: (-1, (16,), "Toledo"), 22: (1, (), "Tulsa"), 23: (1, (30, 30), "Seaway"),
    24: (-1, (22,), "Longview, TX - Anchorage"), 25: (1, (), "Southern Louisiana"), 26: (0, (48,), "LOOP"), 27: (1, (), "Longhorn"), 28: (1, (20,), "Osage"),
    32: (1, (24,), "Basin"), 33: (-1, (16,), "Frontier Aspen"), 36: (-1, (40,), "Capline"), 37: (1, (24,), "Clovelly - NORCO"), 38: (1, (), "Clovelly - NORCO"),
    39: (1, (), "Delta"), 40: (-1, (18,), "Houma - Convent"), 41: (-1, (22,), "Houston - Houma"), 42: (1, (24,), "Mars"), 44: (1, (22,), "Ship Shoal"),
    45: (1, (24,), "Express"), 46: (1, (20,), "Platte"), 47: (1, (36,), "Keystone"), 48: (1, (30,), "Keystone"), 49: (1, (30,), "Keystone"), 50: (1, (30,), "Keystone"),
    51: (-1, (), "Amdel"), 57: (1, (22,), "Mesa"), 62: (-1, (), "Midland, TX - Corsicana"), 63: (1, (20,), "West Texas Gulf"), 64: (-1, (), "Witchia Falls"),
    65: (1, (20,), "Corsicana, TX - Longview"), 68: (1, (48,), "Trans Alaska"), 69: (-1, (24,), "Portland"), 70: (1, (16,), "Butte"), 71: (-1, (10,), "Buxton"),
    72: (1, (12,), "Glacier"), 73: (-1, (16,), "Junction to Rodeo"), 74: (1, (), "Santa Maria"), 78: (1, (), "Pakota, IL - Corsicana"), 79: (1, (22,), "Mid Valley"), 82: (1, (16,), "Minncan"), 83: (1, (24, 16), "Minnesota"),
    84: (1, (12,), "White Cliffs"), 85: (1, (22,), "Martinsville"), 86: (1, (24,), "Owensboro"), 87: (1, (20,), "Robinson"), 88: (1, (), "Dieterich"),
    89: (1, (16,), "Front Range"), 90: (1, (20, 20), "Cushing - Whiting"), 91: (-1, (), "Ponca City - Wichita"), 93: (-1, (), "Odessa"), 94: (-1, (), "Centurion"),
    106: (1, (24, 36), "TransMountain"), 107: (1, (20,), "TransMountain"), 108: (1, (16,), "TransMountain"), 109: (1, (), "Corsicana, TX - Nederland"), 110: (-1, (), "Northstar"),
    111: (-1, (), "Endicott"), 112: (1, (), "Badami"), 113: (1, (14,), "Alpine"), 114: (1, (24,), "Kuparuk"), 115: (-1, (), "Milne"), 116: (1, (), "Sales Oil"),
    117: (1, (), "Lisburne"), 118: (1, (), "OT-21"), 119: (1, (), "San Joaquin"), 124: (1, (12,), "Poplar"), 126: (1, (16,), "Four Bears"), 129: (-1, (12,), "Rocky Mountain"),
    131: (-1, (8,), "Rocky Mountain"), 132: (1, (16,), "Rocky Mountain"), 135: (1, (12,), "Rocky Mountain"), 137: (1, (16,), "CK Red River"), 141: (-1, (), "Coffeyville"),
    149: (-1, (16,), "Western Refining"), 152: (1, (), "Hunt"), 164: (1, (), "Koch"), 166: (1, (), "Koch"), 167: (-1, (), "Koch"), 168: (1, (), "Koch"),
    169: (1, (), "TEPPCO"), 170: (1, (), "Eagle Ford"), 171: (1, (), "TEPPCO"), 172: (1, (), "TEPPCO"), 175: (1, (), "TEPPCO"), 178: (-1, (10,), "Salt Lake Crude"),
    179: (-1, (36,), "Alberta Clipper"), 180: (1, (20,), "BridgeTex"), 181: (-1, (36,), "Gulf Coast"), 182: (1, (24,), "Pony Express"), 184: (1, (20,), "Cactus"),
    185: (1, (30,), "Dakota Access"), 190: (1, (12,), "Double H"), 193: (1, (), "Belle Fourche"), 196: (1, (), "Belle Fourche"), 200: (-1, (10,), "Paline"),
    202: (1, (), "Seminole"), 203: (-1, (18,), "Cushing to Ponca"), 204: (1, (20,), "Diamond"), 208: (-1, (26,), "West Texas Gulf"), 209: (1, (), "EPIC"),
    210: (1, (26,), "Cactus"), 211: (1, (), "Ironhorse"), 213: (1, (30,), "Bayou Bridge"), 214: (1, (24,), "Bayou Bridge"), 216: (1, (24,), "Midland to Sealy"),
    217: (1, (36,), "Sealy to ECHO"), 218: (1, (30,), "Gray Oak"), 219: (1, (30,), "Gray Oak"), 220: (1, (), "Gray Oak"), 221: (1, (20,), "Gray Oak"), 222: (1, (16,), "Saddlehorn"),
    223: (1, (20,), "Saddlehorn"), 224: (1, (30,), "ETCO"), 240: (1, (), "Wink to Webster"),
}
# Lines that carried no crude oil in 2025, or next to none, what they are called, and why.
IDLE = {
    73: ("Line 200", "Phillips 66 files it as idle"), 74: ("Line 300", "Phillips 66 files it as idle"), 78: ("Pegasus", "no company files it with FERC for 2025"),
    202: ("Seminole Red", "it carried gas liquids until January 2026"), 69: ("the Portland–Montreal line", "Montreal has its oil from the west"),
}
# And the states in which only a part of a line is idle.
PARTLY = {82: ({"IA", "IL", "MO", "WI"}, ("the Wood River line", "no company files it with FERC for 2025"))}
# What a line can carry, thousands of barrels a day, and who says so: {line: (most, paper)}.
CAPACITY = {
    7: (540, "Enbridge"), 10: (300, "CER"), 11: (360, "Hart Energy, 2019"), 19: (778, "S&P Global and Enbridge"), 23: (950, "Enterprise 10-K, 2025"), 27: (275, "Global Energy Monitor"),
    32: (450, "Global Energy Monitor"), 36: (300, "Global Energy Monitor"), 45: (310, "CER"), 71: (38, "Phillips 66 10-K, 2025"), 72: (124, "Phillips 66 10-K, 2025"),
    84: (100, "Energy Transfer 10-K, 2022"), 91: (100, "Phillips 66 10-K, 2025"), 93: (140, "Phillips 66 10-K, 2025"), 106: (890, "CER"), 137: (235, "Global Energy Monitor"),
    180: (440, "Global Energy Monitor"), 182: (400, "Global Energy Monitor"), 185: (750, "Phillips 66 10-K, 2025"), 203: (130, "Phillips 66 10-K, 2025"),
    210: (720, "Global Energy Monitor"), 213: (480, "Phillips 66 10-K, 2025"), 214: (480, "Phillips 66 10-K, 2025"), 216: (620, "Enterprise 10-K, 2025"),
    218: (900, "Phillips 66 10-K, 2025"), 219: (900, "Phillips 66 10-K, 2025"), 223: (290, "Global Energy Monitor"), 224: (750, "Phillips 66 10-K, 2025"),
    240: (1500, "Oil & Gas Journal"), 47: (630, "CER"), 48: (630, "CER"), 49: (630, "CER"), 50: (630, "CER"),
}
# Lines that share what the regulator says they can carry together, thousands of barrels a day: each has its part as the 2.5th power of its bore.
TOGETHER = {"Gretna": (3220, (4, 179)), "Sarnia": (1038, (7, 8))}
# Lines that companies file with FERC, or the Canada Energy Regulator has, and the federal map hasn't drawn: from, to, miles, inches, 1 if it runs one way, whose,
# and the most it can carry where that is published, thousands of barrels a day.
UNDRAWN = [
    ("Flanagan", "Patoka", 168, 24, 1, "Illinois Extension Pipeline"), ("Midland", "Colorado City", 85, 24, 1, "Sunrise Pipeline"),
    ("Colorado City", "Wichita Falls", 178, 24, 1, "Sunrise Pipeline"), ("Houston", "Beaumont", 103, 30, 1, "Seaway Crude Pipeline"),
    ("Beaumont", "Houston", 79, 36, 1, "South Bow"), ("Wood River", "Patoka", 55, 22, 0, "Marathon Pipe Line"), ("Freeport", "Houston", 61, 36, 0, "Seaway Crude Pipeline"),
    ("Wink", "El Paso", 195, 20, 1, "Kinder Morgan Wink Pipeline"), ("Johnsons Corner", "Mandan", 110, 16, 1, "Tesoro High Plains Pipeline"),
    ("Wink", "Crane", 76, 26, 0, "Plains Oryx Permian Basin Pipeline"), ("Crane", "Midland", 71, 16, 0, "Plains Oryx Permian Basin Pipeline"),
    ("Stockbridge", "Detroit", 60, 16, 1, "Enbridge Pipelines (Toledo)"), ("Toledo", "Detroit", 44, 16, 1, "Marathon Pipe Line"), ("Sarnia", "Nanticoke", 120, 20, 1, "Enbridge Line 7", 180), ("Kern County", "San Francisco Bay", 265, 20, 1, "San Pablo Bay Pipeline"),
    ("Jal", "Midland", 83, 24, 0, "Plains Oryx Permian Basin Pipeline"), ("Jal", "Midland", 90, 20, 0, "Enterprise Interstate Crude"), ("Wink", "Midland", 107, 24, 0, "Enterprise Interstate Crude"),
]
LONE = {"El Paso": (-106.39, 31.77), "Mandan": (-100.88, 46.85), "Detroit": (-83.15, 42.28)}  # where three of those end, at a refinery each

# The refineries of each of EIA's refining districts, by state, and the Texas ones that aren't in its Gulf Coast district.
DISTRICT = {"IL": "2A", "IN": "2A", "KY": "2A", "TN": "2A", "MI": "2A", "OH": "2A", "MN": "2B", "WI": "2B", "ND": "2B", "SD": "2B", "OK": "2C", "KS": "2C", "MO": "2C", "NE": "2C", "AR": "3D",
            "NM": "3E", "TX": "3B", "LA": "3C", "MS": "3D", "AL": "3D", "WV": "AP", "NJ": "EC", "DE": "EC"}
INLAND = {"El Paso", "Big Spring", "Borger", "Sunray", "Tyler", "San Antonio", "Three Rivers", "Nixon"}
NORTH = {"Shreveport", "Cotton Valley", "Princeton"}
COAST = {"Pascagoula", "Saraland"}
APPALACHIA = {"Warren", "Bradford"}
SERIES = {**{d: f"MCRRI{d}1" for d in ("2A", "2B", "2C", "3A", "3B", "3C", "3D", "3E", "AP", "EC")}, "4": "MCRRIP41", "5": "MCRRIP51"}
SHUT = {("TX", "Houston", 289000): 3}  # Lyondell's refinery ran for the last time in the first months of 2025: the first month without it
PADD = {s: p for p, states in {1: "ME NH VT MA RI CT NY NJ PA DE MD DC VA WV NC SC GA FL", 2: "OH MI IN IL WI MN IA MO ND SD NE KS OK KY TN", 3: "TX LA MS AL AR NM", 4: "MT ID WY UT CO", 5: "WA OR CA NV AZ AK HI"}.items() for s in states.split()}
STATE = {"Montana": "MT", "New Mexico": "NM", "Utah": "UT", "Wyoming": "WY", "Colorado": "CO", "California": "CA"}


def series(archive, wanted):
    """Monthly series of EIA's bulk file, thousands of barrels: {id: [the year's 12 values]}, and {id: the month before}."""
    out, before, ids = {}, {}, {f"PET.{w}.M".encode(): w for w in wanted}
    with zipfile.ZipFile(archive) as z, z.open(z.namelist()[0]) as f:
        for line in f:
            at = line.find(b'"PET.', 0, 40)
            if at < 0 or (w := ids.get(line[at + 1 : line.index(b'"', at + 1)])) is None:
                continue
            said = dict((a, b) for a, b in json.loads(line)["data"])
            out[w], before[w] = [float(said.get(f"{YEAR}{m:02}") or 0) for m in range(1, 13)], float(said.get(f"{YEAR - 1}12") or 0)
    if missing := set(wanted) - set(out):
        raise ValueError(f"EIA's file has no {sorted(missing)}")
    return out, before


def yearly(archive, name):
    """A yearly series of EIA's bulk file for the year, thousands of barrels a day."""
    with zipfile.ZipFile(archive) as z, z.open(z.namelist()[0]) as f:
        line = next(line for line in f if f'"PET.{name}.A"'.encode() in line[:60])
    return dict((a, b) for a, b in json.loads(line)["data"])[str(YEAR)] / sum(DAYS)


def words(path):
    return subprocess.run(["pdftotext", "-layout", path, "-"], capture_output=True, text=True, check=True).stdout


def plain(name):
    return re.sub(r"[^a-z]", "", name.lower())


def texas(sources):
    """Crude oil and condensate of each Texas county in each month, thousands of barrels. The Railroad Commission reports each district by month, and
    each county of them for the newest month only, September 2026: a county keeps its part of its district."""
    month = {m.upper(): i for i, m in enumerate(calendar.month_name) if m}
    district = {plain(c): k.replace("RTX", "").lstrip("0") for k, v in facts.DISTRICTS["TX"].items() for c in v.split()}
    pumped = {}
    for path in sorted(glob.glob(f"{sources}/crude-2025/own423_*_rrc180_*.pdf")):
        for page in words(path).split("\f"):
            if (m := re.search(r"FINAL STATEMENT FOR THE MONTH OF (\w+), (\d{4})", page)) and int(m[2]) == YEAR:
                for line in page.splitlines():
                    if r := re.match(r"(\d\d|\d[A-E])\s+[\d,]+\s+[\d,]+\s+[\d,]+\s+[\d,]+\s+[\d,]+\s+[\d,]+\s+([\d,]+)", line):
                        pumped[r[1].lstrip("0"), month[m[1]]] = float(r[2].replace(",", "")) / 1000
    if len(pumped) != 13 * 12:
        raise ValueError(f"{len(pumped)} months of Texas's districts, not 156")
    counties = Counter()
    for line in words(f"{sources}/crude-2025/2026-09-monthly-production-county-oil.pdf").splitlines():
        if r := re.match(r"\s*([A-Z][A-Z .']*?)\s{2,}[\d,]+\s+([\d,]+)\s+([\d,]+)\s*$", line):
            counties[plain(r[1])] += sum(float(v.replace(",", "")) for v in r.groups()[1:])
    return pumped, counties, district


def leases(sources):
    """Crude oil from the Interior Department's leases in each county of the year, barrels: {state: {county: barrels}}."""
    out = defaultdict(Counter)
    with open(f"{sources}/crude-2025/onrr-calendar-year-production.csv", encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            if r["Calendar Year"] == str(YEAR) and r["Product"] == "Oil (bbl)" and r["County"] and r["State"] in STATE:
                out[STATE[r["State"]]][plain(r["County"])] += float(r["Volume"].replace(",", "") or 0)
    return out


def dakota(sources):
    """North Dakota's crude oil by county and month, barrels: {county: [12 values]}."""
    names, out = [], defaultdict(lambda: [0.0] * 12)
    for line in words(f"{sources}/crude-2025/nd-county-oil.pdf").splitlines():
        if line.split()[:1] == ["Date"]:
            names = [plain(n) for n in re.sub("Golden Valley", "GoldenValley", line).split()[1:]]
        elif r := re.match(rf"\s*(\d+)-{YEAR}\s+(.*)", line):
            for n, v in zip(names, r[2].split(), strict=True):
                out[n][int(r[1]) - 1] = float(v.replace(",", ""))
    return out


def centres(sources):
    """The middle of every county, metres on the map: {(state, county): (x, y)}."""
    out = {}
    with zipfile.ZipFile(f"{sources}/counties-gazetteer.zip") as z:
        for line in io.TextIOWrapper(z.open(z.namelist()[0]), encoding="utf-8").read().splitlines()[1:]:
            c = [v.strip() for v in re.split(r"[\t|]", line)]
            out[c[0], plain(re.sub(r" (County|Parish|Borough|Census Area|Municipality)$", "", c[3]))] = network.albers(float(c[-1]), float(c[-2]))
    return out


class Web:
    """The crude lines as somewhere that oil can move: places, and arcs from one to another."""

    def __init__(self, folder=DATA):
        head, arrays, _ = fit.unpack(f"{folder}/lines.bin.gz")
        with open(f"{folder}/facts.json") as f:
            said = json.load(f)
        unit, starts, inner = head["unit"], arrays["istart"], arrays["inner"].reshape(-1, 2)
        xy = arrays["nodes"].reshape(-1, 2).astype(float) * unit
        self.links = np.flatnonzero(arrays["layer"] == network.LAYERS.index("crude"))
        self.feature, self.state = arrays["feature"][self.links].astype(int), [head["states"][s] for s in arrays["state"][self.links]]
        self.company = [said["companies"][c]["name"] for c in arrays["company"][self.links]]
        self.miles = arrays["miles"][self.links] / 1000
        self.inches, self.strands, self.known = (arrays[k][self.links].astype(int) for k in ("inches", "strands", "known"))
        self.places, self.at, self.called = [], {}, []
        self.shape, self.ends = [], []
        for i in self.links:
            a, b = int(arrays["a"][i]), int(arrays["b"][i])
            self.shape.append(np.vstack([xy[a], inner[starts[i] : starts[i + 1]].astype(float) * unit, xy[b]]))
            self.ends.append((self.place(("line", a), xy[a]), self.place(("line", b), xy[b])))
        later = {b for _, b in self.ends}
        for link, (a, b) in enumerate(self.ends):
            if (f := int(self.feature[link])) in FEEDERS and a not in later:  # Express starts at the same point as Keystone, and has its oil apart
                self.ends[link] = self.place(("feed", f), self.places[a]), b
        self.cuts = defaultdict(list)

    def place(self, name, xy):
        if name not in self.at:
            self.at[name] = len(self.places)
            self.called.append(name)
            self.places.append((float(xy[0]), float(xy[1])))
        return self.at[name]

    def idle(self, link):
        """What a link that carries nothing is called, and why it doesn't, or None."""
        f = int(self.feature[link])
        return IDLE.get(f) or (PARTLY[f][1] if f in PARTLY and self.state[link] in PARTLY[f][0] else None)

    def name(self, place):
        """What a place was called when it was made."""
        return self.called[place] if isinstance(self.called[place], tuple) else (self.called[place],)

    def nearest(self, link, p):
        """(metres off, how far along the link from 0 to 1) of the point of a link nearest to a place."""
        s = self.shape[link]
        u, v = s[:-1], np.diff(s, axis=0)
        long = np.hypot(*v.T)
        t = np.clip(np.divide(((p - u) * v).sum(1), long**2, out=np.zeros(len(u)), where=long > 0), 0, 1)
        off = np.hypot(*(u + t[:, None] * v - p).T)
        k = int(off.argmin())
        return float(off[k]), float((long[:k].sum() + t[k] * long[k]) / long.sum()) if long.sum() else 0.0

    def along(self, link, part):
        """The point a part of the way along a link, from 0 to 1."""
        s = self.shape[link]
        far = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(s, axis=0).T))])
        return np.array([np.interp(part * far[-1], far, s[:, k]) for k in (0, 1)])

    def apart(self, a, b):
        """(metres between two links where they are nearest, how far along the first, and the second)."""
        off, to, at = min((*self.nearest(b, self.along(a, t)), t) for t in np.linspace(0, 1, 201))
        return off, at, to

    def cut(self, link, along, at):
        """The place a fraction of the way along a link, cutting it there, or the end of it if that is next to it."""
        miles = self.miles[link]
        if along * miles < 2 or (1 - along) * miles < 2:
            return self.ends[link][along > 0.5]
        for f, p in self.cuts[link]:
            if abs(f - along) * miles < 2:
                return p
        p = self.place(("cut", link, len(self.cuts[link])), at)
        self.cuts[link].append((along, p))
        return p


def pipes(web, link):
    """The pipes of a link side by side, inches: as its company files them, or as the map has them."""
    filed = FILED.get(int(web.feature[link]), (0, (), ""))[1]
    return filed if filed else (int(web.inches[link]),) * int(web.strands[link])


def area(sizes):
    return sum(math.pi / 4 * model.bore(d) ** 2 for d in sizes)


def speed(barrels, sizes):
    """Metres a second of a flow in thousands of barrels a day."""
    return barrels * 1000 * BARREL / 86400 / area(sizes)


def middling(web):
    """The speed of a full line: the middle one of all those whose capacity is published, and whose pipe is filed."""
    first = {int(f): i for i, f in reversed(list(enumerate(web.feature)))}
    return float(np.median([speed(most, pipes(web, first[f])) for f, (most, _) in CAPACITY.items() if f in first and FILED.get(f, (0, ()))[1]]))


def built(web):
    """Lays the arcs: every line in the ways it runs, cut and tied where it meets a hub, and the lines that only the filings have."""
    full = middling(web)
    hubs = {name: web.place(("hub", name), network.albers(x, y)) for name, (x, y, *_) in (HUBS | LONE).items()}
    ties, tied = [], set()
    for name, (_, _, km, *by) in HUBS.items():
        p = np.array(web.places[hubs[name]])
        for link in range(len(web.links)):
            f = int(web.feature[link])
            if web.idle(link) or (f, name) in PASSING:
                continue
            near = [e for e in web.ends[link] if web.name(e)[0] != "feed" and math.dist(web.places[e], p) <= km * 1000]
            if not near:
                off, along = web.nearest(link, p)
                if off > (by[0] if by else min(km, BY)) * 1000:
                    continue
                near = [web.cut(link, along, p)]
            for e in near:
                if (e, name) not in tied:
                    tied.add((e, name))
                    ties.append((e, hubs[name], math.dist(web.places[e], p) / MILE))
    for f, g in MEET:
        (off, at, to), i, j = min((web.apart(i, j), i, j) for i in np.flatnonzero(web.feature == f) for j in np.flatnonzero(web.feature == g))
        ties.append((web.cut(i, at, web.along(i, at)), web.cut(j, to, web.along(j, to)), off / MILE / OFF))
    at_hub = {e for e, _ in tied}
    count = Counter(e for ends in web.ends for e in ends)
    for link, ends in enumerate(list(web.ends)):
        for e in ends:
            if count[e] == 1 and e not in at_hub and web.name(e)[0] != "feed" and not web.idle(link):
                p = np.array(web.places[e])
                off, other, along = min((*web.nearest(o, p)[:1], o, web.nearest(o, p)[1]) for o in range(len(web.links)) if o != link and not web.idle(o))
                if off <= TIE * 1000:
                    ties.append((e, web.cut(other, along, p), off / MILE))
    met = {e for e, _, _ in ties}
    web.loose = [(link, side) for link, pair in enumerate(web.ends) for side, e in enumerate(pair) if count[e] == 1 and e not in met and web.name(e)[0] != "feed" and not web.idle(link)]
    pieces, arcs, share = [], [], {}
    for most, those in TOGETHER.values():
        rest = most - sum(CAPACITY[f][0] for f in those if f in CAPACITY)
        loose = [f for f in those if f not in CAPACITY]
        room = {f: sum(model.bore(d) ** 2.5 for d in FILED[f][1]) for f in loose}
        share |= {f: rest * r / sum(room.values()) for f, r in room.items()}
    share |= {9: share[4]}  # the same pipes, before the border
    length, before = Counter(), {}
    for link, f in enumerate(map(int, web.feature)):
        before[link] = length[f]
        length[f] += web.miles[link]
    for link, (a, b) in enumerate(web.ends):
        f = int(web.feature[link])
        most = 0.0 if web.idle(link) else CAPACITY[f][0] if f in CAPACITY else share.get(f) or area(pipes(web, link)) * full * 86400 / BARREL / 1000
        stops = [(0.0, a), *sorted(web.cuts[link]), (1.0, b)]
        for (s, u), (t, v) in zip(stops, stops[1:]):
            way = FILED.get(f, (0,))[0]
            long = web.miles[link] * (t - s)
            wide = next((d for upto, d in WIDTHS.get(f, ()) if before[link] + web.miles[link] * (s + t) / 2 <= upto * length[f]), 0)
            room = most if wide in (0, max(pipes(web, link))) else min(most, area((wide,)) * full * 86400 / BARREL / 1000)
            pieces.append((link, s, t, u, v, room, wide))
            if most:
                arcs += [(u, v, long, room, len(pieces) - 1, 1)] * (way >= 0) + [(v, u, long, room, len(pieces) - 1, -1)] * (way <= 0)
    extra = []
    for a, b, long, size, way, whose, *known in UNDRAWN:
        most = known[0] if known else area((size,)) * full * 86400 / BARREL / 1000
        extra.append({"from": a, "to": b, "miles": long, "inches": size, "company": whose, "most": most})
        arcs += [(hubs[a], hubs[b], long, most, -len(extra), 1)] + [(hubs[b], hubs[a], long, most, -len(extra), -1)] * (way == 0)
    for a, b, long in ties:
        arcs += [(a, b, OFF * long + 0.5, math.inf, None, 0), (b, a, OFF * long + 0.5, math.inf, None, 0)]
    return hubs, pieces, arcs, extra, full


def refineries(folder=DATA):
    with gzip.open(f"{folder}/sites.json.gz") as f:
        d = json.load(f)
    r, out = d["kinds"]["refineries"], []
    for i in range(r["count"]):
        state, name, size = r["state"][i], r["name"][i], r["size"][i]
        if "," in state or not size:
            continue
        if state == "PA":
            district = "AP" if name in APPALACHIA else "EC"
        elif state == "TX" and name in INLAND:
            district = "3A"
        elif state == "LA" and name in NORTH:
            district = "3D"
        elif name in COAST:
            district = "3C"
        else:
            district = DISTRICT.get(state) or str(PADD[state])
        out.append({"number": i, "state": state, "name": name, "company": r["company"][i], "size": size, "district": district, "xy": (r["x"][i] * d["unit"], r["y"][i] * d["unit"])})
    return out


# Canadian cargoes by the refinery in EIA's list: (state, place) to the name and size it has in the list of refineries.
BOUGHT = {
    ("PA", "WARREN"): ("Warren", 70000), ("IN", "WHITING REFINERY"): ("Whiting", 440000), ("IL", "JOLIET"): ("Joliet", 275000), ("IL", "ROBINSON"): ("Robinson", 266000),
    ("MN", "PINE BEND REFINERY"): ("Saint Paul", 375000), ("MN", "ST PAUL PARK REFINING CO LLC"): ("Saint Paul", 111000), ("IL", "CITGO LEMONT"): ("Lemont", 194120),
    ("IL", "WOOD RIVER"): ("Wood River", 367500), ("OH", "LIMA"): ("Lima", 185000), ("OH", "TOLEDO"): ("Toledo", 180000), ("KS", "EL DORADO"): ("El Dorado", 165000),
    ("MI", "DETROIT"): ("Detroit", 152000), ("WI", "SUPERIOR"): ("Superior", 50000), ("KS", "MCPHERSON"): ("McPherson", 117100), ("OK", "TULSA WEST PLANT"): ("Tulsa West", 91020),
    ("KS", "COFFEYVILLE"): ("Coffeyville", 136000), ("TX", "BAYTOWN"): ("Baytown", 588000), ("TX", "DEER PARK"): ("Deer Park", 340000), ("TX", "GALVESTON BAY"): ("Galveston Bay", 665000),
    ("TX", "BEAUMONT"): ("Beaumont", 634400), ("TX", "SWEENY"): ("Sweeny", 286000), ("AL", "TUSCALOOSA"): ("Tuscaloosa", 52500), ("MT", "LAUREL"): ("Laurel", 64000),
    ("MT", "GREAT FALLS"): ("Great Falls", 27000), ("UT", "SALT LAKE CITY"): ("Salt Lake City", 57600), ("WY", "RAWLINS"): ("Sinclair", 92000),
    ("WA", "CHERRY POINT REFINERY"): ("Ferndale", 251000), ("WA", "FERNDALE"): ("Ferndale", 110500), ("WA", "ANACORTES"): ("Anacortes", 122000), ("WA", "PUGET SOUND"): ("Anacortes", 149000),
}
BILLINGS = {"PHILLIPS 66": 69500, "PAR MONTANA LLC": 62900}
# Where the rest of Canada's oil is sold on, by the state that EIA's list has it in. Nobody knows yet where on the Gulf the last of it goes.
SOLD = {"OK": "Gulf", "IL": "Gulf", "TX": "Gulf", "LA": "Gulf", "MS": "Gulf", "AL": "Gulf", "MT": "Billings", "WY": "Guernsey", "CO": "Guernsey", "ND": "Clearbrook",
        "KS": "Gulf", "OH": "Lima", "IN": "Chicago", "WA": "Ferndale"}
# The lines from Alberta to Montana, and how many miles of Alberta's own lines come before each: Express starts at Hardisty, and the others at the border,
# where the Rangeland and Milk River lines end.
FEEDERS = {45: 0.0, 72: 200.0, 89: 200.0}
WELLS = (38, 39, 42, 44)  # the lines that bring the Gulf's oil ashore
SLOPE = (110, 111, 112, 113, 114, 115, 116, 117, 118)  # and the North Slope's to the head of the Trans Alaska line
HEAVY = ("Houston", "Beaumont", "Corpus Christi", "Freeport", "Lake Charles", "Baton Rouge", "St. James", "Norco")  # where the Gulf can refine or ship it
TEXAN = 0.15  # the part of the Gulf's oil that comes ashore in Texas, whose lines out to sea no map here has
ENDYMION = 425  # thousands of barrels a day that the Endymion line can bring to LOOP's tanks at Clovelly, which no map here has either: Global Energy Monitor


def border(twin):
    return sqlite3.connect(f"file:{glob.glob(f'{twin}/**/Border.sqlite', recursive=True)[0]}?mode=ro", uri=True)


def cargoes(twin, refineries_):
    """What each refinery bought from Canada by land in each month, and what was sold on at each hub, thousands of barrels a day. What came to the Gulf
    by ship and rail is among what landed there, and what went by sea to other coasts never comes near a line: `away` has both, for the year."""
    number = {(r["state"], r["name"], r["size"]): r["number"] for r in refineries_}
    to, on, away = defaultdict(lambda: np.zeros(12)), defaultdict(lambda: np.zeros(12)), Counter()
    with border(twin) as c:
        asked = "select period, state, site, processor, entry_padd, sum(kbbl) from crude_imports where period like ? group by 1, 2, 3, 4, 5"
        for period, state, site, who, padd, kbbl in c.execute(asked, (f"{YEAR}-%",)):
            m = int(period[5:]) - 1
            v = kbbl / DAYS[m]
            if str(padd) == "3":
                away[state] += v * DAYS[m] / 365
                continue
            at = ("Billings", BILLINGS[who]) if site == "BILLINGS REFINERY" and who in BILLINGS else BOUGHT.get((state, site))
            if at:
                to[number[(state, *at)]][m] += v
            elif state in SOLD:
                on[SOLD[state]][m] += v
            else:
                away[state] += v * DAYS[m] / 365  # by sea to California, Alaska and the East Coast
    return to, on, away


def statistics(sources):
    """Statistics Canada's crude oil account: {(province, line): [12 values]}, thousands of barrels a day."""
    out = defaultdict(lambda: np.zeros(12))
    with zipfile.ZipFile(f"{sources}/crude-2025/statcan-25100063-eng.zip") as z:
        for r in csv.DictReader(io.TextIOWrapper(z.open("25100063.csv"), encoding="utf-8-sig")):
            if r["REF_DATE"].startswith(f"{YEAR}-") and "Cubic metres" in r.values() and r["VALUE"]:
                m = int(r["REF_DATE"][5:7]) - 1
                out[r["GEO"], next(v for k, v in r.items() if k.startswith("Supply"))][m] = float(r["VALUE"]) / BARREL / 1000 / DAYS[m]
    return out


def account(twin):
    """EIA's figures, thousands of barrels a day in each month: {name: array of 12}."""
    none = "ME NH VT MA RI CT NJ DE MD DC NC SC GA MN IA WI WA OR HI ID MI".split()  # EIA has no oil wells there, or for Michigan another name
    want = {f"pumped {s}": f"MCRFP{s}1" for s in PADD if s not in none} | {"pumped MI": "MCRFP_SMI_1", "pumped Gulf": "MCRFP3FM1", "pumped slope": "MANFPAK1"}
    want |= {f"refined {d}": s for d, s in SERIES.items()} | {f"refined P{p}": f"MCRRIP{p}1" for p in range(1, 6)}
    want |= {f"{k} P{p}": f"{s}P{p}1" for k, s in (("landed", "MCRIM"), ("sent", "MCREX"), ("stored", "MCRSC")) for p in range(1, 6)}
    want |= {f"adjusted P{p}": f"MCRUA_R{p}0_1" for p in range(1, 6)} | {f"blended P{p}": f"M_EPC0_TVP_R{p}0_MBBL" for p in range(1, 6)}
    want |= {f"rail {a}-{b}": f"ESM_EPC0_RAIL_R{b}0-{'NCA' if a == 'CA' else f'R{a}0'}_MBBL" for a, b in (("2", 1), ("2", 5), ("2", 3), ("4", 3), ("4", 1), ("4", 2), ("CA", 1), ("CA", 3), ("CA", 5))}
    want["stored Cushing"] = "MCRST_YCUOK_1"
    archive = glob.glob(f"{twin}/**/PET.zip", recursive=True)[0]
    got, before = series(archive, sorted(set(want.values())))
    out = {k: np.array(got[v]) / DAYS for k, v in want.items()}
    at = want["stored Cushing"]
    return out | {"stored Cushing": np.diff([before[at], *got[at]]) / DAYS, "foreign P2": yearly(archive, "8_NA_8R0F_R20_MBBL") * sum(DAYS)}


class Month:
    """Everything that goes in and comes out in a month, as `put` at each place for each kind of oil, and the ways that only it takes."""

    def __init__(self):
        self.put, self.arcs, self.heavy, self.said = defaultdict(float), [], 0.0, defaultdict(float)

    def add(self, place, oil, much, what):
        if much:
            self.put[place, oil] += much
            self.said[place, what] += much


def supply(web, hubs, twin, sources):
    """The oil that enters and leaves the network in each of the year's months, and the accounts behind it."""
    said, those, canada = account(twin), refineries(), statistics(sources)
    bought, sold, away = cargoes(twin, those)
    middle, lease, dak = centres(sources), leases(sources), dakota(sources)
    rrc, counties, district = texas(sources)
    months, fetched, lone = [Month() for _ in range(12)], {}, defaultdict(float)
    lines, full = [k for k in range(len(web.links)) if not web.idle(k)], middling(web)
    ends = Counter(e for pair in web.ends for e in pair)
    kind = {k: int(web.feature[k]) for k in lines}

    def fetch(name, p, km):
        """The place for something off the lines, and the ways from it to the hubs about it, or else to the nearest line."""
        if name not in fetched:
            at = web.place(name, p)
            ways = [(h, d / MILE) for d, h in sorted((math.dist(web.places[h], p), h) for h in hubs.values()) if d <= km * 1000][:6]
            if not ways:
                (off, along), link = min((web.nearest(k, np.array(p)), k) for k in lines)
                ways = [(web.cut(link, along, p), off / MILE)] if off <= km * 1000 or name[0] == "county" else []
            fetched[name] = at, ways
        return fetched[name]

    # Weld County's oil is nearly all under private land, and the leases hardly show it. What they show elsewhere in Colorado is all there is.
    leased = {s: {c: v / 365000 for c, v in lease[s].items() if (s, c) in middle} for s in STATE.values()}
    # What the Midwest's refineries say they had from abroad in the year, of what was bought in their names.
    named = sum(float(bought[r["number"]] @ DAYS) for r in those if PADD[r["state"]] == 2 and r["number"] in bought)
    kept = min(1.0, said["foreign P2"] / named)
    texan = Counter()
    for c, v in counties.items():
        texan[district.get(c)] += v
    for m, month in enumerate(months):
        pumped = {p: said["pumped Gulf"][m] * (p == 3) + sum(v[m] for k, v in said.items() if k.startswith("pumped ") and PADD.get(k[7:]) == p) for p in range(1, 6)}
        # What EIA can't explain, and what is blended in, come in with what is pumped.
        grown = {p: 1 + (said[f"adjusted P{p}"][m] + said[f"blended P{p}"][m]) / v for p, v in pumped.items()}
        half = (said["rail 4-1"][m] + said["rail 4-2"][m]) / 2
        rail = {"ND": said["rail 2-1"][m] + said["rail 2-5"][m] + said["rail 2-3"][m], "UT": said["rail 4-3"][m], "CO": half, "WY": half}
        for s, padd in PADD.items():
            if f"pumped {s}" not in said or padd == 1 or s == "AK":
                continue
            oil = max(0.0, said[f"pumped {s}"][m] * grown[padd] - rail.get(s, 0))
            if s == "TX":
                part = {c: (rrc[district[c], m + 1] + (rrc["6E", m + 1] if district[c] == "6" else 0)) * v / texan[district[c]] for c, v in counties.items() if c in district and v}
            elif s == "ND":
                part = {c: v[m] for c, v in dak.items() if v[m]}
            elif s == "CO":
                part = {c: v for c, v in leased[s].items() if c != "weld"}
                part["weld"] = max(0.0, said["pumped CO"][m] - sum(part.values()))
            else:
                part = leased.get(s)
            if part:
                for c, v in part.items():
                    month.add(fetch(("county", s, c), middle[s, c], GATHER)[0], US, v * oil / sum(part.values()), "wells")
            else:
                loose = Counter()
                for k in lines:
                    for e in web.ends[k]:
                        if web.state[k] == s and ends[e] == 1:
                            loose[e] += area(pipes(web, k))
                for e, v in loose.items():
                    month.add(e, US, oil * v / loose.total(), "wells")
                if not loose:
                    lone[s, ""] += oil * DAYS[m] / 365
        sea = {web.ends[k][FILED[f][0] < 0]: area(pipes(web, k)) * full for k, f in kind.items() if f in WELLS and ends[web.ends[k][FILED[f][0] < 0]] == 1}
        sea[hubs["Clovelly"]] = ENDYMION * 1000 * BARREL / 86400
        sea[hubs["Houston"]] = TEXAN / (1 - TEXAN) * sum(sea.values())
        for e, v in sea.items():
            month.add(e, US, said["pumped Gulf"][m] * grown[3] * v / sum(sea.values()), "wells")
        slope = {e: area(pipes(web, k)) for k, f in kind.items() if f in SLOPE for e in web.ends[k] if ends[e] == 1}
        slope[hubs["Prudhoe Bay"]] = area((48,))  # the field at the head of the line, which fills most of it
        for e, v in slope.items():
            month.add(e, US, said["pumped slope"][m] * v / sum(slope.values()), "wells")
        # Refineries: what each bought from Canada, and the rest of its district's oil by the room each has left.
        open_ = [r for r in those if m + 1 < SHUT.get((r["state"], r["name"], r["size"]), 13)]
        need = {r["number"]: float(bought[r["number"]][m]) * (kept if PADD[r["state"]] == 2 else 1) if r["number"] in bought else 0.0 for r in those}
        room = Counter()
        for r in open_:
            room[r["district"]] += max(0.0, r["size"] / 1000 - need[r["number"]])
        for r in open_:
            d, n = r["district"], need[r["number"]]
            left = max(0.0, said[f"refined {d}"][m] - sum(need[o["number"]] for o in open_ if o["district"] == d))
            share = left * max(0.0, r["size"] / 1000 - n) / room[d]
            r.setdefault("run", np.zeros(12))[m] = share + n
            place, ways = fetch(("refinery", r["number"]), r["xy"], REFINE)
            r["reached"] = bool(ways)
            if ways:
                month.add(place, US, -share, "refinery")
                month.add(place, CANADA, -n, "refinery")
        month.add(next(web.ends[k][1] for k, f in kind.items() if f == 68), US, sum(r["run"][m] for r in open_ if r["state"] == "AK" and r["reached"]) - said["pumped slope"][m], "sent")
        for name, v in sold.items():
            if name != "Gulf":
                month.add(hubs[name], CANADA, -v[m], "sold")
                month.add(hubs[name], US, v[m], "sold")
        month.heavy = sold["Gulf"][m] + (1 / kept - 1) * sum(need[r["number"]] for r in those if PADD[r["state"]] == 2)
        # Ontario and Quebec, through Michigan.
        ontario, quebec = (canada[p, "Input to Canadian refineries"][m] - canada[p, "Imports"][m] for p in ("Ontario", "Quebec"))
        for h, v in {"Sarnia": 281.0, "Nanticoke": 113.5}.items():
            month.add(hubs[h], CANADA, -ontario * v / 394.5, "sent")
        here = min(canada["Ontario", "Imports"][m], said["sent P2"][m])
        month.add(hubs["Sarnia"], US, -here, "sent")
        month.add(hubs["Montreal"], US, here - said["sent P2"][m], "sent")
        month.add(hubs["Montreal"], CANADA, -quebec, "sent")
        # Canada's west coast: what goes abroad by ship, and the refinery there, as full as Canada's others.
        west = "Export to the United States by other modes of transport"
        ships = canada["Alberta", "Export to other countries"][m] + max(0.0, canada["Alberta", west][m] - sum(said[f"rail CA-{p}"][m] for p in (1, 3, 5)))
        month.add(hubs["Burnaby"], CANADA, -ships - 54.7 * canada["Canada", "Input to Canadian refineries"][m] / 1935, "sent")
        month.add(hubs["Cromer"], CANADA, sum(canada[p, "Export to the United States by pipelines"][m] for p in ("Manitoba", "Saskatchewan")), "canada")
        alberta = web.place("Alberta", web.places[hubs["Hardisty"]])
        month.add(alberta, CANADA, month.heavy - sum(v for (_, oil), v in month.put.items() if oil == CANADA), "canada")
        month.arcs += [(alberta, hubs["Hardisty"], 0.0), (alberta, hubs["Edmonton"], 0.0)]
        montana = web.place("Montana", web.places[hubs["Hardisty"]])
        month.arcs += [(alberta, montana, 0.0, said["landed P4"][m])] + [(montana, web.at["feed", f], miles) for f, miles in FEEDERS.items()]
        # Ships and stores. What the East Coast refines and doesn't pump, land or get by rail comes to it from the Gulf by sea.
        east = said["refined P1"][m] + said["sent P1"][m] + said["stored P1"][m] - pumped[1] - sum(said[f"{k} P1"][m] for k in ("landed", "adjusted", "blended"))
        east = max(0.0, east - said["rail 2-1"][m] - said["rail 4-1"][m] - sum(r["run"][m] - need[r["number"]] for r in open_ if PADD[r["state"]] == 1 and r["reached"]))
        said.setdefault("by sea", np.zeros(12))[m] = east
        landed, sent = (web.place(("sea", w), web.places[hubs["Houston"]]) for w in ("landed", "sent"))
        shipped = sum(r["run"][m] for r in open_ if PADD[r["state"]] == 3 and not r["reached"])  # to Pascagoula and a few small ones that no line here reaches
        month.add(landed, US, said["landed P3"][m] + said["rail 4-3"][m] + said["rail 2-3"][m] - shipped, "landed")
        month.add(sent, US, -said["sent P3"][m] - east, "sent")
        month.arcs += [a for h in PORTS[3] for a in ((landed, hubs[h], 0.0), (hubs[h], sent, 0.0, LOADS.get(h, math.inf)))]
        for h in ("Freeport", "Beaumont"):  # the reserve's own caverns, and most of the Gulf's tanks
            month.add(hubs[h], US, -said["stored P3"][m] / 2, "store")
        # The Pacific's refineries have the North Slope's oil and the rest of the world's by ship, and the Bakken's by rail. Those no line reaches take theirs first.
        pacific = web.place(("sea", "Pacific"), web.places[hubs["Los Angeles"]])
        month.add(pacific, US, sum(r["run"][m] - need[r["number"]] for r in open_ if PADD[r["state"]] == 5 and r["state"] != "AK" and r["reached"])
                  - sold["Ferndale"][m] - sum(v for (p, oil), v in month.put.items() if oil == US and web.name(p)[:2] == ("county", "CA")), "landed")
        month.arcs += [(pacific, hubs[h], 0.0) for h in PORTS[5]]
        month.add(hubs["Cushing"], US, -said["stored Cushing"][m], "store")
        month.add(hubs["Patoka"], US, said["stored Cushing"][m] - said["stored P2"][m], "store")
        month.add(hubs["Guernsey"], US, -said["stored P4"][m], "store")
        month.add(hubs["Wood River"], US, said["rail 4-2"][m], "landed")
    wells, works = ([at for name, (at, _) in fetched.items() if name[0] == kind_] for kind_ in ("county", "refinery"))
    near = [(w, r, OFF * d / MILE) for w in wells for r in works if (d := math.dist(web.places[w], web.places[r])) <= GATHER * 1000]
    for month in months:
        month.arcs += near + [(at, h, OFF * d) if name[0] == "county" else (h, at, OFF * d) for name, (at, ways) in fetched.items() for h, d in ways]
    return months, said, those, dict(lone), away


def moved(count, arcs, month, ours=(), gulf=()):
    """The cheapest way for a month's oil: every way there is, the flow of each kind in it, and what found no room, in and out, by place."""
    every = arcs + [(a, b, cost, *(most or (math.inf,)), None, 0) for a, b, cost, *most in month.arcs]
    n, steps = len(every), len(STEPS)
    about = {a[4]: (a[2], a[3]) for a in every if a[4] is not None}
    number = {g: i for i, g in enumerate(sorted(about))}
    spots = [(p, oil, v) for (p, oil), v in month.put.items() if abs(v) > 1e-9]
    steps_at, spots_at = 2 * n, 2 * n + len(about) * steps
    sales_at = spots_at + len(spots)
    size = sales_at + len(gulf) + 1  # the last is what nobody on the Gulf could get
    cost, upper = np.zeros(size), np.full(size, np.inf)
    cells = [c for i, h in enumerate(gulf) for c in ((CANADA * count + h, sales_at + i, 1.0), (US * count + h, sales_at + i, -1.0), (2 * count + len(about), sales_at + i, 1.0))]
    cells.append((2 * count + len(about), size - 1, 1.0))
    cost[-1] = OTHER
    for k, (a, b, miles, most, group, _) in enumerate(every):
        for oil in (US, CANADA):
            j = k + oil * n
            cells += [(oil * count + a, j, 1.0), (oil * count + b, j, -1.0)]
            if group is None:
                cost[j], upper[j] = miles, most
            else:
                cells.append((2 * count + number[group], j, 1.0))
                upper[j] = 0.0 if oil == CANADA and group in ours else np.inf
    for g, (miles, most) in about.items():
        for s, (low, high) in enumerate(zip((0.0, *STEPS), STEPS)):
            j = steps_at + number[g] * steps + s
            upper[j] = (high - low) * most
            cost[j] = miles * (1 + (high ** (CROWD + 1) - low ** (CROWD + 1)) / (CROWD + 1) / (high - low))
            cells.append((2 * count + number[g], j, -1.0))
    right = np.zeros(2 * count + len(about) + 1)
    right[-1] = month.heavy
    for i, (p, oil, v) in enumerate(spots):
        right[oil * count + p] = v
        cells.append((oil * count + p, spots_at + i, math.copysign(1.0, v)))
        upper[spots_at + i], cost[spots_at + i] = abs(v), OTHER
    rows, where, value = zip(*cells)
    got = linprog(cost, A_eq=coo_array((value, (rows, where)), shape=(len(right), len(cost))).tocsr(), b_eq=right, bounds=np.column_stack([np.zeros(len(cost)), upper]), method="highs")
    if got.status:
        raise ValueError(got.message)
    left = [(p, oil, math.copysign(x, v)) for (p, oil, v), x in zip(spots, got.x[spots_at:sales_at]) if x > 1e-6]
    return every, got.x[:n], got.x[n : 2 * n], left


ABROAD = {"Gretna", "Cromer", "Hardisty", "Edmonton", "Regina", "Sarnia", "Montreal", "Burnaby", "Nanticoke"}
DISTRICTS = {"Cushing": 2, "Patoka": 2, "Wood River": 2, "Chicago": 2, "Flanagan": 2, "Superior": 2, "Clearbrook": 2, "Twin Cities": 2, "Lima": 2, "Toledo": 2, "Stockbridge": 2, "Detroit": 2,
             "McPherson": 2, "El Dorado, KS": 2, "Ponca City": 2, "Tioga": 2, "Johnsons Corner": 2, "Steele City": 2, "Mandan": 2, "Guernsey": 4, "Casper": 4, "Baker": 4, "Platteville": 4,
             "Billings": 4, "Salt Lake City": 4, "Rangely": 4, "Trenton": 2, "Prudhoe Bay": 5, "Kern County": 5, "Los Angeles": 5, "Anacortes": 5, "Ferndale": 5, "San Francisco Bay": 5}


def homes(web, hubs, arcs):
    """The district of each place, 0 abroad and 3 at sea off the Gulf: {place: district}. Where a line is tied to a hub, it is where the hub is."""
    out = {p: 0 if h in ABROAD else DISTRICTS.get(h, 3) for h, p in hubs.items()}
    out |= {a: out[b] for a, b, *_, group, _ in arcs if group is None and b in hubs.values() and a not in out}
    for link, ends in enumerate(web.ends):
        for p in (*ends, *(c for _, c in web.cuts.get(link, ()))):
            s, f = web.state[link], int(web.feature[link])
            out.setdefault(p, PADD[s] if s in PADD else 3 if f in WELLS else 5 if f in SLOPE else 0)
    numbers = {r["number"]: PADD[r["state"]] for r in refineries()}
    for p, name in enumerate(web.called):
        if p not in out:
            kind = name[0] if isinstance(name, tuple) else name
            out[p] = PADD[name[1]] if kind == "county" else numbers[name[1]] if kind == "refinery" else {"landed": 3, "sent": 3, "Pacific": 5}[name[1]] if kind == "sea" else 0
    return out


def between(crossed):
    """Oil that lines take from district to district, as EIA counts it: from where it gets in a line to where it gets out, whatever lies between."""
    out = defaultdict(lambda: np.zeros(12))
    for f in {k[2] for k in crossed if k[2] is not None}:
        q = {k[:2]: v.copy() for k, v in crossed.items() if k[2] == f}
        for m in range(12):
            here = {k: v[m] for k, v in q.items() if v[m] > 0}
            while way := next(((a, b, c) for a, b in here for b2, c in here if b2 == b and here[a, b] > 1e-9 and here[b, c] > 1e-9), None):
                a, b, c = way
                through = min(here[a, b], here[b, c])
                here[a, b] -= through
                here[b, c] -= through
                if a != c:
                    here[a, c] = here.get((a, c), 0) + through
            for k, v in here.items():
                out[k][m] += v
    return dict(out)


def solved(twin, sources, folder=DATA):
    web = Web(folder)
    hubs = {name: web.place(("hub", name), network.albers(x, y)) for name, (x, y, *_) in (HUBS | LONE).items()}
    months, said, those, lone, away = supply(web, hubs, twin, sources)
    hubs, pieces, arcs, extra, full = built(web)
    flow, more, left, ports = np.zeros((len(pieces), 2, 12)), np.zeros((len(extra), 2, 12)), [], defaultdict(lambda: np.zeros(12))
    home, crossed, hops = homes(web, hubs, arcs), defaultdict(lambda: np.zeros(12)), defaultdict(lambda: np.zeros(12))
    ours = {i for i, piece in enumerate(pieces) if int(web.feature[piece[0]]) in OURS}
    for m, month in enumerate(months):
        every, us, canada, rest = moved(len(web.places), arcs, month, ours, [hubs[h] for h in HEAVY])
        for (a, b, _, _, group, way), *q in zip(every, us, canada):
            if home[a] != home[b] and sum(q):
                crossed[home[a], home[b], None if group is None else int(web.feature[pieces[group][0]]) if group >= 0 else extra[-group - 1]["company"]][m] += sum(q)
            if group is not None:
                (flow[group] if group >= 0 else more[-group - 1])[:, m] += np.multiply(q, way)
            elif sum(q):
                ends = web.name(a)[0], web.name(b)[0]
                way = "sea" if "sea" in ends else "gathering" if "county" in ends or "refinery" in ends else "tie"
                hops[a, b, WAYS.index(way), 0][m] += sum(q)
                if way == "sea":
                    ports[web.name(a if ends[0] == "sea" else b)[1], web.name(b if ends[0] == "sea" else a)[1]][m] += sum(q)
        left.append(rest)
    return {"web": web, "hubs": hubs, "pieces": pieces, "flow": flow, "extra": extra, "more": more, "left": left, "months": months, "said": said,
            "refineries": those, "lone": lone, "away": away, "full": full, "ports": dict(ports), "hops": dict(hops), "crossed": dict(crossed), "home": home, "ties": [a for a in arcs if a[4] is None]}


WHAT = ("wells", "refinery", "landed", "sent", "store", "canada", "sold", "other")  # what goes in at a place, or out of it
WAYS = ("undrawn", "tie", "gathering", "sea")  # a line that only its filing has, a joint between lines, a short way to a well or a refinery, and a ship's berth
TRICKLE = 0.01  # of what a line can carry: what the sharing out left in it, and no way that oil is sent
FILING = 9  # in `known`: the pipe that its company files with FERC
PAPERS = {"CER": "the Canada Energy Regulator", "Global Energy Monitor": "Global Energy Monitor", "Hart Energy, 2019": "Hart Energy", "Oil & Gas Journal": "Oil & Gas Journal", "Enbridge": "Enbridge",
          "S&P Global and Enbridge": "S&P Global and Enbridge", "Enterprise 10-K, 2025": "Enterprise\u2019s annual report", "Phillips 66 10-K, 2025": "Phillips 66\u2019s annual report", "Energy Transfer 10-K, 2022": "Energy Transfer\u2019s annual report"}
# What is held out, and what the first answer said of it, before anyone had looked and anything was mended for it. Bead BD-1084 has that answer, with the hash of
# this file as it was. Thousands of barrels a day from district to district and at the regulator's points, and by how much companies' barrel-miles were missed.
FIRST = {"moves": {"2>3": 1595, "3>2": 103, "4>2": 1049, "2>4": 98, "4>3": 64}, "points": {"Gretna": 2753, "Keystone": 581, "Sarnia": 692, "Line 9": 238, "Burnaby": 467, "Sumas": 190}, "companies": 0.174}
MOVES = {"2>3": "MCRMPP3P21", "3>2": "MCRMPP2P31", "4>2": "MCRMPP2P41", "2>4": "MCRMPP4P21", "4>3": "MCRMPP3P41"}
# Whose barrel-miles are for other lines than the map has under its name: it sold Trans Mountain.
ELSEWHERE = {"Kinder Morgan"}


def measured(twin):
    """The Canada Energy Regulator's measured flows for the year, thousands of barrels a day. Those at Gretna and Sarnia have gas liquids in them."""
    asked = {"Gretna": ("enbridge-mainline", ("ex-Gretna",)), "Sarnia": ("enbridge-mainline", ("Into-Sarnia",)), "Keystone": ("keystone", ("International boundary at or near Haskett, Manitoba",)),
             "Line 9": ("enbridge-line9", ("system",)), "Burnaby": ("trans-mountain", ("Burnaby", "Westridge")), "Sumas": ("trans-mountain", ("Sumas",))}
    out = {}
    for name, (file, points) in asked.items():
        with open(f"{twin}/sources/cer/{file}-throughput-and-capacity.csv", encoding="utf-8-sig") as f:
            rows = [r for r in csv.DictReader(f) if r["Year"] == str(YEAR) and r["Key Point"] in points and "refined" not in r["Product"] and r["Throughput (1000 m3/d)"]]
        out[name] = sum(float(r["Throughput (1000 m3/d)"]) * DAYS[int(r["Month"]) - 1] for r in rows) / 365 / BARREL
    return out


def compared(r, twin, folder):
    """The answer beside everything that was held out, and the first answer with it."""
    web, D = r["web"], np.array(DAYS) / 365
    moves = {f"{a}>{b}": float(v @ D) for (a, b), v in between(r["crossed"]).items()}
    got, _ = series(glob.glob(f"{twin}/**/PET.zip", recursive=True)[0], sorted(MOVES.values()))
    eia = {k: sum(got[s]) / 365 for k, s in MOVES.items()}
    over = {k: sum(float(v @ D) for (a, b, f), v in r["crossed"].items() if (a, b) == way and f in lines) for k, way, lines in (("Gretna", (0, 2), (1, 4, 179)), ("Keystone", (0, 2), (50,)), ("Sarnia", (2, 0), (7, 8)), ("Sumas", (0, 5), (107,)))}
    for k, f, hub in (("Line 9", 10, "Montreal"), ("Burnaby", 106, "Burnaby")):
        p = web.places[r["hubs"][hub]]
        i = min((i for i, x in enumerate(r["pieces"]) if int(web.feature[x[0]]) == f), key=lambda i: min(math.dist(web.places[e], p) for e in r["pieces"][i][3:5]))
        over[k] = abs(float(r["flow"][i].sum(0) @ D))
    cer = measured(twin)
    with open(f"{folder}/facts.json") as f:
        own = {c["name"]: c["barrels_a_day"]["crude"] / 1000 for c in json.load(f)["companies"] if (c.get("barrels_a_day") or {}).get("crude")}
    miles, pipe = Counter(), Counter()
    for (link, s, t, *_), q in zip(r["pieces"], r["flow"]):
        c, long = web.company[link], web.miles[link] * (t - s)
        miles[c] += abs(float(q.sum(0) @ D)) * long
        pipe[c] += long * len(pipes(web, link))
    both = {c: (miles[c], own[c] * pipe[c]) for c in miles if c in own and c not in ELSEWHERE}
    off = lambda said, true: sum(abs(said[k] - true[k]) for k in true) / sum(true.values())
    return {
        "moves": {k: [FIRST["moves"][k], round(moves.get(k, 0)), round(v)] for k, v in eia.items()}, "moves_error": [round(off(FIRST["moves"], eia), 3), round(off({k: moves.get(k, 0) for k in eia}, eia), 3)],
        "points": {k: [FIRST["points"][k], round(over[k]), round(v)] for k, v in cer.items()}, "points_error": [round(off(FIRST["points"], cer), 3), round(off(over, cer), 3)],
        "companies": len(both), "companies_error": [FIRST["companies"], round(sum(abs(a - b) for a, b in both.values()) / sum(b for _, b in both.values()), 3)],
        "near": int(sum(abs(a - b) < b / 4 for a, b in both.values())),
    }


def named(twin):
    """What each drawn line is called, having made sure that the tables above still speak of the lines they were written for."""
    label = {line.feature: line.label for line in network.drawing(f"{twin}/Geography.sqlite")["crude"]}
    flat = lambda s: re.sub(r"[^a-z0-9]", "", s.lower())
    for f, (_, _, name) in FILED.items():
        if flat(name) not in flat(label.get(f, "")):
            raise ValueError(f"line {f} is {label.get(f)}, and not {name}")
    if missing := (set(CAPACITY) | set(IDLE) | set(PARTLY) | set(FEEDERS) | set(WIDTHS) | {f for _, those in TOGETHER.values() for f in those}) - set(FILED):
        raise ValueError(f"lines {sorted(missing)} have no name to know them by")
    return label


def sizes(folder, web):
    """Gives the crude lines the pipes that their companies file, and says so in `known`."""
    path = f"{folder}/lines.bin.gz"
    head, arrays, stored = fit.unpack(path)
    first, last = int(web.links[0]), int(web.links[-1]) + 1
    mixes = [tuple(x) for x in head["mixes"]]
    new = {k: arrays[k].copy() for k in ("inches", "strands", "known")}
    new["mix"] = np.r_[arrays["mix"], np.zeros(max(0, last - len(arrays["mix"])), int)]
    for k, link in enumerate(web.links):
        if filed := tuple(sorted(FILED.get(int(web.feature[k]), (0, ()))[1], reverse=True)):
            if len(set(filed)) > 1 and filed not in mixes:
                mixes.append(filed)
            new["inches"][link], new["strands"][link], new["known"][link], new["mix"][link] = filed[0], len(filed), FILING, mixes.index(filed) + 1 if len(set(filed)) > 1 else 0
    known, miles = new["known"][first:last], web.miles
    return fit.pack(path, {**head, "mixes": mixes}, arrays | new, stored), {"sized": round(float(miles[known > 0].sum()), 1), "listed": round(float(miles[facts.on_list(known) | (known == FILING)].sum()), 1)}


def written(r, folder):
    """Writes every flow: along each part of each line, by the ways between lines, and in and out at each place. The year's mean first, then each month."""
    web, D = r["web"], np.array(DAYS) / 365
    whole = lambda q: np.column_stack([q @ D, q])
    whys = sorted({why for k in range(len(web.links)) if (why := web.idle(k))})
    head = {"year": YEAR, "first": int(web.links[0]), "links": len(web.links), "what": WHAT, "ways": WAYS, "papers": sorted(set(PAPERS.values())), "still": whys, "supposed": round(r["full"], 3)}
    p = Packer()
    parts, flow = r["pieces"], r["flow"]
    paper = lambda f: 0 if f not in CAPACITY and not any(f in those for _, those in TOGETHER.values()) else 1 + head["papers"].index(PAPERS[CAPACITY[f][1] if f in CAPACITY else "CER"])
    p.add("link", "H", [x[0] for x in parts], 1)
    p.add("from", "H", [round(x[1] * 65535) for x in parts])
    p.add("to", "H", [round(x[2] * 65535) for x in parts])
    p.add("a", "H", [x[3] for x in parts])
    p.add("b", "H", [x[4] for x in parts])
    p.add("most", "f", [x[5] for x in parts])
    p.add("wide", "B", [x[6] for x in parts])
    p.add("paper", "B", [paper(int(web.feature[x[0]])) for x in parts])
    p.add("still", "B", [1 + whys.index(why) if (why := web.idle(x[0])) else 0 for x in parts])
    p.add("flow", "f", whole(flow.sum(1)).T.ravel())
    p.add("canada", "f", whole(flow[:, CANADA]).T.ravel())
    hops = {k: v for k, v in r["hops"].items() if np.abs(v).max() > 1e-6} | {(r["hubs"][e["from"]], r["hubs"][e["to"]], 0, i): q.sum(0) for i, (e, q) in enumerate(zip(r["extra"], r["more"]))}
    hops = sorted(hops.items())
    p.add("hop_a", "H", [k[0] for k, _ in hops])
    p.add("hop_b", "H", [k[1] for k, _ in hops])
    p.add("hop_way", "B", [k[2] for k, _ in hops])
    p.add("hop_flow", "f", whole(np.array([v for _, v in hops])).T.ravel())
    puts = defaultdict(lambda: np.zeros(12))
    for m, month in enumerate(r["months"]):
        for (place, what), v in month.said.items():
            puts[place, WHAT.index(what)][m] += v
        for place, _, v in r["left"][m]:
            puts[place, WHAT.index("other")][m] -= v
    puts = sorted(puts.items())
    p.add("put_at", "H", [k[0] for k, _ in puts])
    p.add("put_what", "B", [k[1] for k, _ in puts])
    p.add("put_flow", "f", whole(np.array([v for _, v in puts])).T.ravel())
    p.add("district", "B", [r["home"][i] for i in range(len(web.places))])
    return p.write(f"{folder}/crude.bin.gz", {**head, "parts": len(parts), "hops": len(hops), "puts": len(puts), "places": len(web.places)})


def main(twin, sources, folder=DATA):
    label = named(twin)
    r = solved(twin, sources, folder)
    web, D, said = r["web"], np.array(DAYS) / 365, r["said"]
    beside = compared(r, twin, folder)
    size = written(r, folder)
    lines_size, totals = sizes(folder, web)
    runs = np.zeros(len(web.links), bool)  # whether there is more than a trickle in it in some month, as crude.ts has it
    for (link, *_, most, _), q in zip(r["pieces"], r["flow"]):
        runs[link] |= np.abs(q.sum(0)).max() >= max(0.05, TRICKLE * most)
    still = defaultdict(float)
    for k in range(len(web.links)):
        if why := web.idle(k):
            still[why] += web.miles[k]
    unused = sum(web.miles[k] for k in range(len(web.links)) if not web.idle(k) and not runs[k])
    accounts = {}
    for p in range(1, 6):
        pumped = said["pumped Gulf"] * (p == 3) + sum(v for k, v in said.items() if k.startswith("pumped ") and PADD.get(k[7:]) == p)
        brought = sum(v * ((b == p) - (a == p)) for (a, b, _), v in r["crossed"].items() if 0 not in (a, b))
        railed = sum(v * ((k[-1] == str(p)) - (k[5] == str(p))) for k, v in said.items() if k.startswith("rail ") and "CA" not in k)
        one = {"pumped": pumped, **{k: said[f"{k} P{p}"] for k in ("adjusted", "blended", "landed")}, "lines": brought, "rail": railed, "ships": said["by sea"] * ((p == 1) - (p == 3))}
        gone = {k: said[f"{k} P{p}"] for k in ("refined", "sent", "stored")}
        one |= gone | {"missing": sum(gone.values()) - sum(one.values())}  # what the district used that nothing here brought it, or less than none
        accounts[p] = {k: [round(float(x), 2) for x in np.r_[(v + np.zeros(12)) @ D, v + np.zeros(12)]] for k, v in one.items()}
    other = np.array([sum(abs(v) for _, _, v in rows) / 2 for rows in r["left"]])
    with open(f"{folder}/facts.json") as f:
        body = json.load(f)
    body["totals"]["crude"] |= totals
    body["crude"] = {
        "year": YEAR, "links": len(web.links), "miles": round(float(web.miles.sum()), 1), "moving": round(float(web.miles[runs].sum()), 1), "unused": round(float(unused), 1),
        "still": [{"name": name, "why": why, "miles": round(v, 1)} for (name, why), v in sorted(still.items(), key=lambda t: -t[1])], "other": round(float(other @ D)), "refined": round(float(sum(said[f"refined P{p}"] for p in range(1, 6)) @ D)),
        "counted": sum(1 for f in {int(f) for f in web.feature} if f in CAPACITY or any(f in those for _, those in TOGETHER.values())), "filed": round(float(sum(web.miles[k] for k in range(len(web.links)) if FILED.get(int(web.feature[k]), (0, ()))[1])), 1),
        "undrawn": [{k: e[k] for k in ("from", "to", "miles", "inches", "company")} for e in r["extra"]], "districts": accounts, "beside": beside,
    }
    text = json.dumps(body, separators=(",", ":"), ensure_ascii=False)  # all of it before the file is opened
    with open(f"{folder}/facts.json", "w") as f:
        f.write(text)
    print(json.dumps({"crude.bin.gz": size, "lines.bin.gz": lines_size, "lines": len(label), **{k: body["crude"][k] for k in ("links", "miles", "moving", "unused", "still", "other", "refined", "counted", "filed", "beside")}}, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    main(*sys.argv[1:])
