"""The plants the pipelines connect: python3 -B web/scripts/national/sites.py TWIN SOURCES [OUT]

Tank farms, pump stations, refineries, gas plants, LNG, power plants and the rest, each from the public file that lists it. The
map draws them and the flow solver doesn't use them, so this can run without the rest of the build.

The federal files also give street addresses and telephone numbers. None of them is read here.
"""
import csv
import glob
import gzip
import io
import json
import os
import re
import sqlite3
import sys
import zipfile
from collections import Counter

import facts
from names import spoken
from network import albers

UNIT = 10  # metres in one step of a position
# How well a place is known: to the plant itself, to about a mile, or only to its town or ZIP code.
PLANT, MILE, TOWN = 0, 1, 2
CLOSE = {"WITHIN 40 FEET", "WITHIN 166 FEET"}
# More than all the tanks of Cushing, the largest oil hub in the country, hold together. One listing says 95 million barrels.
TOO_MUCH = 60_000_000
# The federal lists say when each record was last checked, and the year given for a list here is the latest of those.
STATES = {"Alabama": "AL", "Alaska": "AK", "Arkansas": "AR", "California": "CA", "Colorado": "CO", "Delaware": "DE", "Hawaii": "HI", "Illinois": "IL", "Indiana": "IN", "Iowa": "IA", "Kansas": "KS", "Kentucky": "KY", "Louisiana": "LA", "Michigan": "MI", "Minnesota": "MN", "Mississippi": "MS", "Montana": "MT", "Nevada": "NV", "New Jersey": "NJ", "New Mexico": "NM", "North Dakota": "ND", "Ohio": "OH", "Oklahoma": "OK", "Pennsylvania": "PA", "Tennessee": "TN", "Texas": "TX", "Utah": "UT", "Virginia": "VA", "Washington": "WA", "West Virginia": "WV", "Wisconsin": "WI", "Wyoming": "WY"}

# An LNG plant in PHMSA's reports → the same one in the federal list of terminals, which says where it stands.
TERMINAL = {
    "10101": "LAKE CHARLES TERMINAL",
    "10341": "COVE POINT LNG IMPORT TERMINAL",
    "10394": "FREEPORT LNG IMPORT TERMINAL",
    "10721": "SABINE PASS LNG LP - SABINE PASS LNG IMPORT TERMINAL",
    "10801": "GOLDEN PASS LNG IMPORT TERMINAL",
    "10802": "CAMERON LNG LLC - CAMERON LNG IMPORT FACILITY",
    "10864": "GULF LNG ENERGY",
    "11041": "SLNG STATION 9999 ELBA ISLAND (IMPORT)",
    "11061": "CORPUS CHRISTI LNG",
    "11161": "CONOCOPHILLIPS KENAI LNG PLANT",
    "11421": "CALCASIEU PASS LNG",
    "11461": "DISTRIGAS LNG FACILITY",
    "11481": "ECOELECTRICA LNG TERMINAL",
    "11581": "AMERICAN LNG HIALEAH TERMINAL",
}
# Terminals outside PHMSA's reports, in other countries or at sea: the name to give, its state or country, and what it does.
BEYOND = {
    "CANAPORT LNG": ("Saint John LNG", "New Brunswick, Canada", "import"),
    "ENERGIA COSTA AZUL TERMINAL": ("Energía Costa Azul", "Baja California, Mexico", "import"),
    "NORTHEAST GATEWAY ENERGY BRIDGE LLC": ("Northeast Gateway", "the sea off Massachusetts", "import"),
}
# LNG plants reported with no ZIP code that has a place → the town, township or county in their names, in the Census's lists.
NAMED = {
    "10221": ("places", "NC", "Huntersville town"),
    "10222": ("cousubs", "NC", "Bentonville township"),
    "10223": ("places", "TN", "Nashville-Davidson metropolitan government (balance)"),
    "10224": ("counties", "NC", "Robeson County"),
    "10241": ("places", "MA", "Fall River city"),
    "10821": ("places", "WI", "Rice Lake city"),
    "10822": ("cousubs", "WI", "Ixonia town"),
    "10961": ("places", "MT", "West Yellowstone town"),
    "11181": ("places", "UT", "Magna metro township"),
    "11301": ("places", "NH", "Manchester city"),
    "11302": ("places", "NH", "Concord city"),
    "11303": ("cousubs", "NH", "Tilton town"),
    "11361": ("counties", "PR", "San Juan Municipio"),
}

CODES = set("AL AK AZ AR CA CO CT DE FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY".split())
# Short names the sources have in capitals, which `spoken` would take for words.
SHORT = {w.upper(): w for w in "ABC AES AFB AKA ALON ARCO ASIG BKEP BNSF CCPS CHP CHS CPD CPL CRC CTI CVR DCP DFW DIA DTW EOG EOTT EPIC EPTC ERPC FBO FDX FHR HF HWRT IES IMTT IPC IPT JAX JP KMI LBC LC LCP LNG LPG MFH MMGL MRC NC NE NGLs NH NK NW OKC PBF PDV PMI PPL PSNC RTW SE SFPP SPFF SPLC STUSCO SW TE TLP TRT UCAR ULSD UPI WE WPCP WPMT WRB YPF BioUrja ConocoPhillips ExxonMobil PetroSource SemGroup SemLink TotalEnergies".split()}
FORM = re.compile(r",?\s+(L\.?L\.?C\.?|L\.?P\.?|L\.?L\.?P\.?|LTD\.?|INC\.?|INCORPORATED|LIMITED PARTNERSHIP|CORP\.?|CORPORATION|COMPANY)(?=$|\s*[-/(,])", re.I)


def called(name, short=True):
    """A plant's or company's name as a person would write it, without its legal form."""
    name = " ".join((name or "").replace(";", ",").split())
    if name.upper() in ("", "NOT AVAILABLE", "NONE", "UNKNOWN", "N/A"):
        return ""
    letters = re.sub(r"\(.*?\)|[^A-Za-z]", "", name)
    shout = letters.isupper() and len(letters) > 3
    if shout:
        name = name.upper()
    if short:
        for _ in range(2):
            name = FORM.sub("", name)
        # The name it trades under, a form in the middle, and a long aside.
        name = re.sub(r"^.*\bD/?B/?A\s+", "", name, flags=re.I)
        name = re.sub(r",?\s+L\.?L\.?C\b\.?|, L\.?P\b\.?(?= )|\s*\([^)]{20,}\)", "", name)
    name = re.sub(r"\s+-\s*|\s*-\s+", " - ", name)
    name = spoken(name)
    if shout:
        name = re.sub(r"[A-Za-z][A-Za-z&]*", lambda m: SHORT.get(m[0].upper(), m[0]), name)
        name = re.sub(r"\bMc ?([A-Za-z])", lambda m: "Mc" + m[1].upper(), name)
        name = re.sub(r"^LA (?=[A-Z][a-z])", "La ", name)
        # A state at the end, after a comma.
        name = re.sub(r"(?<=, )([A-Z][a-z])$", lambda m: m[1].upper() if m[1].upper() in CODES else m[1], name)
    return name.replace(" - ", ", ").strip(" ,-")


def features(sources, pattern):
    """Every record of the files a pattern names, in the order they were served."""
    paths = sorted(glob.glob(f"{sources}/{pattern}"))
    if not paths:
        raise FileNotFoundError(f"{sources}/{pattern}")
    for path in paths:
        with open(path) as f:
            yield from (r["attributes"] for r in json.load(f)["features"])


class Listing:
    """One kind of plant: what its source lists, what is kept of it, and why the rest is left out. `also` is a second source,
    for the plants marked as elsewhere."""

    def __init__(self, source, year, also=None):
        self.source, self.year, self.also = source, year, also
        self.listed, self.left, self.kept = 0, Counter(), []

    def leave(self, why):
        self.listed += 1
        self.left[why] += 1

    def keep(self, name, company, state, at, known=PLANT, **about):
        self.listed += 1
        lon, lat = at
        if not (-180 < lon < -50 and 15 < lat < 75):
            raise ValueError(f"{name} is at {lon}, {lat}")
        x, y = albers(lon, lat)
        self.kept.append({"name": name, "company": company if company != name else "", "state": state, "x": round(x / UNIT), "y": round(y / UNIT), "known": known, **about})

    def columns(self, companies):
        """The kept plants, largest first, a column for each thing known of them. A column of nothing but gaps is left out."""
        self.kept.sort(key=lambda p: (-(p.get("size") or 0), p["name"], p["x"], p["y"]))
        out = {k: [p.get(k) for p in self.kept] for k in dict.fromkeys(k for p in self.kept for k in p)}
        out["company"] = [companies.setdefault(c, len(companies)) if c else -1 for c in out["company"]]
        out = {k: v for k, v in out.items() if any(v) or k in ("x", "y", "name")}
        return {"source": self.source, "year": self.year, **({"also": self.also} if self.also else {}), "listed": self.listed, "left": dict(sorted(self.left.items())), "count": len(self.kept), **out}


def close(r):
    return PLANT if r["POSREL"] in CLOSE else MILE


def tanks(sources):
    """Oil and fuel terminals and tank farms (HIFLD). CAPACITY is in barrels: Cushing's eighteen add up to the 89 million that
    the hub is known for."""
    out = Listing("HIFLD petroleum terminals", 2020)
    for r in features(sources, "terminals-us-*.json"):
        if r["STATUS"] != "IN SERVICE":
            out.leave("not in service")
        elif r["STATE"] in ("GM", "GU", "MP"):
            out.leave("in the western Pacific, off this map")
        elif r["TYPE"] == "LNG TERMINAL":
            out.leave("an LNG terminal, which has its own mark")
        else:
            holds = {w.strip() for w in re.split("[,;]", r["COMMODITY"])}
            gas = re.search(r"LPG|NGL|NG UNDERGROUND|EXCHANGE HUB", r["TYPE"])
            letters = "".join(c for c, w in (("c", "CRUDE"), ("f", "REFINED"), ("b", "BIOFUEL"), ("a", "ASPHALT"), ("k", "CHEMICALS")) if w in holds)
            if gas:
                letters = "l" + letters.replace("f", "")
            size = r["CAPACITY"] if 0 < (r["CAPACITY"] or 0) < TOO_MUCH and r["CAPACITY"] >= 1 else None
            name, town = called(r["NAME"]), called(r["CITY"])
            ways = "".join(c for c, w in (("p", "PIPE"), ("m", "MARINE"), ("r", "RAIL"), ("t", "TRUCK")) if "YES" in (r[f"{w}_IN"], r[f"{w}_OUT"]))
            out.keep(name, called(r["OPERATOR"]) or called(r["OWNER"]), r["STATE"], (r["LONGITUDE"], r["LATITUDE"]), close(r), town=town, size=round(size) if size else None, holds=letters, ways=ways, cave="CAVERN" in r["TYPE"])
    return out


def pumps(sources):
    """Pump stations on oil, fuel and gas-liquids lines (HIFLD)."""
    out = Listing("HIFLD petroleum pumping stations", 2021)
    for r in features(sources, "pumps-us-*.json"):
        if r["STATUS"] != "ACTIVE":
            out.leave("not known to be working")
        elif r["COMMODITY"] == "LIQUID CO2":
            out.leave("moves carbon dioxide")
        else:
            moves = {w.strip() for w in r["COMMODITY"].split(",")}
            letters = "".join(c for c, w in (("c", {"CRUDE"}), ("f", {"REFINED PRODUCT"}), ("l", {"NGL", "LPG"})) if moves & w)
            name = re.sub(r"\s+(Pump(ing)? )?Station$", "", called(r["NAME"]))
            town = called(r["CITY"])
            out.keep(name if len(name) > 2 else town, called(r["OPERATOR"]) or called(r["OWNER"]), r["STATE"], (r["LONGITUDE"], r["LATITUDE"]), close(r), town=town, holds=letters)
    return out


def refineries(sources):
    """Oil refineries and the crude each can distil, barrels a day (EIA Form 820)."""
    out = Listing("EIA refinery capacity", 2024)
    for r in features(sources, "refineries-us-*.json"):
        out.keep(called(r["Site"]), called(r["Company"]) or called(r["Corp"]), STATES[r["State"]], (r["Longitude"], r["Latitude"]), size=round(1000 * (r["Atmos__Crude_Dist"] or 0)) or None, cracks=round(1000 * (r["Catalytic_Cracking"] or 0)) or None)
    return out


def crackers(sources):
    """Ethylene crackers, which make plastics' raw material out of ethane and other gas liquids (EIA)."""
    out = Listing("EIA ethylene crackers", 2023)
    for r in features(sources, "crackers-*.json"):
        out.keep(called(re.sub(r"\(.*?\)", "", r["Site"]).replace("Rogue", "Rouge")), called(r["COMPANY"]), STATES[r["STATE"]], (r["LONGITUDE"], r["LATITUDE"]))
    return out


def processing(sources):
    """Plants that take the liquids and water out of raw gas, and what each could handle and took in, million cubic feet a day
    (EIA Form 757)."""
    out = Listing("EIA gas processing plants", 2017)
    for r in features(sources, "gas-plants-*.json"):
        out.keep(called(r["Plant_Name"]), called(r["Operator"]) or called(re.sub(r"\s*\d+%$", "", r["Owner"] or "")), r["State"], (r["Longitude"], r["Latitude"]), town=called(r["City"]), size=r["Cap_MMcfd"] or None, took=r["Plant_Flow"] or None)
    return out


def rail(sources):
    """Where crude oil went on and off trains in 2017 and 2018 (EIA)."""
    out = Listing("EIA crude oil rail terminals", 2018)
    for r in features(sources, "crude-rail-0*.json"):
        out.keep(called(r["Site_Name"]), "", r["STATE"], (r["LONGITUDE"], r["LATITUDE"]), town=called(r["CITY"]), ways="".join(c for c, w in (("l", "Loading"), ("u", "Unloading")) if w in [h.strip() for h in r["HANDLING"].split(",")]))
    return out


def reserve(sources):
    """The four sites of the Strategic Petroleum Reserve and what their caverns hold when full, barrels (Department of Energy)."""
    out = Listing("Strategic Petroleum Reserve", 2022)
    for r in features(sources, "spr-*.json"):
        out.keep(called(r["Site"]), "US Department of Energy", STATES[r["State"]], (float(r["Longitude"]), float(r["Latitude"])), size=round(1e6 * float(r["Capacity"])), caverns=int(r["Caverns"]))
    return out


def power(twin):
    """Power plants that burned gas over the year, million cubic feet on an average day, and what their gas units can make, MW
    (EIA Forms 923 and 860)."""
    out = Listing("EIA power plants", facts.YEAR)
    db = sqlite3.connect(f"file:{twin}/study/Power.sqlite?mode=ro&immutable=1", uri=True)
    for name, company, state, lon, lat, burned, watts in db.execute("SELECT coalesce(plant_name, name), utility_name, state, longitude, latitude, gas_mcf, any_ng_mw FROM sites WHERE year = ? AND gas_mcf > 0", (facts.YEAR,)):
        if lat is None:
            out.leave("has no position")
        else:
            name, company = called(name, short=False), called(company)
            if re.match(r"\d+ .*\b(Street|St|Road|Rd|Avenue|Ave|Drive|Dr)\b\.?$", name):
                name = f"{company} plant"  # one that is called by its address
            out.keep(name, company, state, (lon, lat), size=round(burned / 1000 / 365, 2) or None, mw=round(watts) if watts else None)
    return out


def gazetteer(sources, name):
    """The middle of each area in one of the Census's lists: by state and name, or by ZIP code."""
    with zipfile.ZipFile(f"{sources}/{name}") as z, z.open(z.namelist()[0]) as f:
        for r in csv.DictReader(io.TextIOWrapper(f, "utf-8"), delimiter="\t"):
            r = {k.strip(): v.strip() for k, v in r.items() if k and v}
            yield ((r["USPS"], r["NAME"]) if "USPS" in r else r["GEOID"]), (float(r["INTPTLONG"]), float(r["INTPTLAT"]))


def lng(twin, sources):
    """Where gas is chilled to a liquid, kept as one or turned back (PHMSA's annual reports). They give a ZIP code and no
    position, so all but the big terminals stand at the middle of their ZIP code or town, and say so."""
    out = Listing("PHMSA LNG annual reports", facts.YEAR, {"source": "HIFLD LNG terminals", "year": 2019})
    placed = {r["NAME"]: r for r in features(sources, "lng-terminals-*.json")}
    zips = dict(gazetteer(sources, "zip-centers.zip"))
    towns = {k: dict(gazetteer(sources, f"{k}-gazetteer.zip")) for k in {k for k, *_ in NAMED.values()}}
    (elm_road,) = sqlite3.connect(f"file:{twin}/study/Power.sqlite?mode=ro&immutable=1", uri=True).execute("SELECT longitude, latitude FROM plants WHERE year = ? AND plant_name = 'Elm Road Generating Station'", (facts.YEAR,))
    number = facts.number
    for r in facts.table(f"{twin}/sources/phmsagas_liquefied_natural_gas_2010_present.zip", f"LNG AR {facts.YEAR} Part B.csv"):
        if not r["FACILITY_NAME"].strip():
            continue  # an operator that reports no plant
        if r["FACILITY_STATUS"] != "In Service":
            out.leave("not in service")
            continue
        if r["TYPE_OF_FACILITY"] == "Mobile/Temporary":
            out.leave("on wheels, with no place of its own")
            continue
        mark, state, does = r["LNG_FACILITY_ID"], r["FACILITY_STATE"], r["FUNCTION_OF_FACILITY"]
        makes, sends = number(r["LIQUEFACTION_RATE"]), number(r["TOTAL_CAPACITY_MMCF"])
        if mark in TERMINAL:
            t = placed[TERMINAL[mark]]
            at, known = (t["LONGITUDE"], t["LATITUDE"]), close(t)
        elif mark == "11441":
            at, known = facts.PLACES["Plaquemines"], MILE
        elif mark == "10823":  # Elm Rd, which stands with the power station of that name
            at, known = tuple(map(float, elm_road)), MILE
        elif mark in NAMED:
            kind, home, town = NAMED[mark]
            at, known = towns[kind][home, town], TOWN
        else:
            at, known = zips[r["FACILITY_ZIP_CODE"][:5]], TOWN
        if "Marine" in does or mark == "10394":  # Freeport reports itself as storage, and its ships load
            role = "both" if makes and sends else "export" if makes else "import"
        elif r["TYPE_OF_FACILITY"] == "Peak Shaving":
            role = "peak"
        elif makes or "Vehicular" in does:
            role = "makes"
        else:
            role = "store"
        name = called(r["FACILITY_NAME"])
        # Some are called no more than "LNG Plant".
        if re.fullmatch(r"(LNG )?(Plant|Storage)( Site)?( \d+)?|Truck Loading Facility", name, re.I):
            name = f"{called(r['PARTA2NAMEOFCOMP'])} {name if name[:3] == 'LNG' else name.lower()}"
        since = re.search(r"\b(19|20)\d\d\b", r["IN_SERVICE_SINCE"])
        out.keep(name, called(r["PARTA2NAMEOFCOMP"]), state, at, known, role=role, size=round(number(r["TOTAL_CAPACITY_BBLS"])) or None, tanks=round(number(r["NO_OF_LNG_TANKS"])) or None, makes=makes or None, sends=sends or None, since=int(since[0]) if since else None)
    for name, (said, where, role) in BEYOND.items():
        t = placed[name]
        out.keep(said, called(t["OWNER"]), where, (t["LONGITUDE"], t["LATITUDE"]), close(t), role=role, sends=1000 * t["CURRENTCAP"] if t["CURRENTCAP"] > 0 else None, elsewhere=True)
    return out


def main(twin, sources, out):
    companies = {}
    kinds = {"lng": lng(twin, sources), "refineries": refineries(sources), "processing": processing(sources), "tanks": tanks(sources), "reserve": reserve(sources), "pumps": pumps(sources), "crackers": crackers(sources), "power": power(twin), "rail": rail(sources)}
    made = {"unit": UNIT, "kinds": {k: v.columns(companies) for k, v in kinds.items()}}
    made["companies"] = list(companies)
    with open(f"{out}/sites.json.gz", "wb") as f:
        f.write(gzip.compress(json.dumps(made, separators=(",", ":"), ensure_ascii=False).encode(), 9, mtime=0))
    for k, v in kinds.items():
        print(f"{k}: {len(v.kept):,} of {v.listed:,}", *(f"{n} {why}" for why, n in v.left.items()), sep=", ")
    print(f"{os.path.getsize(f'{out}/sites.json.gz'):,} bytes")


if __name__ == "__main__":
    main(*sys.argv[1:3], sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.path.dirname(__file__), "../../data/national"))
