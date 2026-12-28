"""The country's compressor stations, made into one list of two federal ones.

HIFLD's list of 2022 has 1,874, gatherers' stations among them, but few of those built since 2018. EPA's has every transmission
station that reports its greenhouse gases, 656 for 2023, with its rated power that year. A station on both is one station, and its
power is EPA's, which is the later. Mountain Valley's three opened after EPA's latest year, so they are from the permit.

Whose line a station is on comes from its name where that says so ("GCX Waha", "TRANSCO STATION 610"), and else from its owners.

EPA's files also give street addresses. None of them is read here.
"""
import json
import math
import re

import numpy as np
from scipy.spatial import cKDTree

import facts
from names import key
from network import MILE, albers, between, miles

YEAR = 2023  # the latest that EPA gives
SURE = 3000  # metres. A station of the older list this near its line is where that list says, and not where EPA does
# Whose list a station's place is from, and its power.
HIFLD, BOTH, EPA, FERC = "", "both", "EPA", "FERC"

# Two records of one company this close are one station whatever they are called, and up to this far off if a name or number is the same.
CLOSE, REACH = 0.5 * MILE, 40 * MILE
# The older list has some stations more than once, this near each other.
AGAIN = 3 * MILE
# How far from its line a station may stand, since EIA draws some lines this far from where they run: one whose name says which line it is
# on, one whose owner has several lines about, and one whose owner has only one.
NAMED, OWNED, ALONE = 25 * MILE, 5 * MILE, 15 * MILE
# The older list names the line's company. Of its stations half are within 0.77 miles of the nearest line of that company, nine in ten
# within 3.2 and 93 in a hundred within this, with no gap on the way that would tell a right line from a wrong one.
ON_LINE = 5 * MILE

# Owner, as EPA's names for it begin → the lines it ran in that year, or owned with others.
OWNERS = {
    "ALLIANCE": ["ALLIANCE"],
    "AMERICAN NATURAL RESOURCES": ["ANR"],
    "APA CORP": ["PERMIAN HIGHWAY"],
    "ATMOS": ["ATMOS TEXAS"],
    "BERKSHIRE HATHAWAY": ["NORTHERN", "KERN RIVER", "EASTERN STORAGE", "CAROLINA", "DOMINION COVE POINT LNG"],
    "CHENIERE": ["CREOLE", "CORPUS CHRISTI", "MIDSHIP"],
    "CMS ENERGY": ["CONSUMERS ENERGY"],
    "DCP": ["CIMARRON RIVER"],
    "DOMINION": ["ENBRIDGE OHIO", "CAROLINA", "MOUNTAINWEST", "OVERTHRUST"],
    "DT MIDSTREAM": ["BLUEWATER", "MILLENNIUM", "NEXUS", "VECTOR"],
    "DTE": ["DTE", "BLUEWATER", "MILLENNIUM", "NEXUS", "VECTOR"],
    "EAGLECLAW": ["PERMIAN HIGHWAY"],
    "EASTERN GAS TRANSMISSION": ["EASTERN STORAGE"],
    "ENBRIDGE": ["TEXAS EASTERN", "ALGONQUIN", "EAST TENNESSEE", "GULFSTREAM MANAGEMENT SERVICES", "MARITIMES NORTHEAST", "NEXUS", "SABAL TRAIL", "SOUTHEAST SUPPLY HEADER", "STRATTON RIDGE", "TEXAS LOUISIANA MARKETS PROJECT", "VALLEY CROSSING", "VECTOR"],
    "ENERGY TRANSFER": ["ENERGY TRANSFER", "ENABLE", "ENABLE MISSISSIPPI RIVER", "ENABLE OKLAHOMA INTRASTATE", "ETC TIGER", "FAYETTEVILLE EXPRESS", "FLORIDA", "MIDCONTINENT EXPRESS", "PANHANDLE EASTERN", "RED BLUFF EXPRESS", "ROVER", "SEA ROBIN", "SOUTHEAST SUPPLY HEADER", "TRANSWESTERN", "TRUNKLINE"],
    "ENLINK": ["ENLINK PROCESSING SERVICES", "BRIDGELINE", "SABINE"],
    "ENTERPRISE": ["ENTERPRISE PRODUCTS", "ACADIAN", "ACADIAN HAYNESVILLE"],
    "EQUITRANS": ["EQT MIDSTREAM"],
    "EXXON MOBIL": ["PERMIAN HIGHWAY"],
    "GIP PILOT": ["COLUMBIA", "COLUMBIA GULF", "GULF XPRESS"],
    "IROQUOIS": ["IROQUOIS"],
    "KINDER MORGAN": ["AMERICA", "CHEYENNE PLAINS", "COLORADO INTERSTATE", "EL PASO", "ELBA EXPRESS", "FAYETTEVILLE EXPRESS", "FLORIDA", "GULF COAST EXPRESS", "HORIZON", "KINDER MORGAN LOUISIANA", "KINDER MORGAN TEXAS", "MIDCONTINENT EXPRESS", "MOJAVE", "PERMIAN HIGHWAY", "RUBY", "SIERRITA", "SOUTH GEORGIA", "SOUTHERN", "TENNESSEE", "TRANSCOLORADO", "WYOMING INTERSTATE"],
    "LOEWS": ["GULF SOUTH", "PETAL STORAGE", "TEXAS"],
    "MPLX": ["MARKWEST ENERGY", "MARKWEST OKLAHOMA"],
    "M6 MIDSTREAM": ["ENBRIDGE"],  # it bought Enbridge's lines in East Texas, by way of Midcoast
    "MDU": ["WBI ENERGY", "GRASSLANDS"],
    "MSIP-SSCC": ["SOUTHERN STAR CENTRAL"],
    "NATIONAL FUEL": ["NATIONAL FUEL SUPPLY", "EMPIRE"],
    "NATIONAL GRID": ["MILLENNIUM"],
    "ONEOK": ["ONEOK", "ONEOK WESTEX", "GUARDIAN", "MIDWESTERN", "NORTHERN BORDER", "OKTEX", "ROADRUNNER", "VIKING"],
    "PG&E": ["PACIFIC ELECTRIC"],
    "REGENCY": ["MIDCONTINENT EXPRESS"],
    "SEMPRA": ["SOUTHERN CALIFORNIA", "SAN DIEGO ELEC"],
    "SOUTHERN CO": ["SOUTHERN", "SOUTH GEORGIA"],
    "SOUTHWEST GAS": ["MOUNTAINWEST", "OVERTHRUST", "QUESTAR SOUTHERN TRAILS LINE"],
    "SPECTRA": ["GULFSTREAM MANAGEMENT SERVICES"],
    "TALLGRASS": ["ROCKIES EXPRESS", "RUBY", "TALLGRASS INTERSTATE", "TRAILBLAZER"],
    "TARGA GCX": ["GULF COAST EXPRESS"],
    "TRANSCANADA": ["ANR", "BISON", "COLUMBIA", "COLUMBIA GULF", "CROSSROADS", "GAS TRANSMISSION NORTHWEST", "GREAT LAKES", "GULF XPRESS", "IROQUOIS", "MILLENNIUM", "NORTH BAJA", "NORTHERN BORDER", "PORTLAND", "TUSCARORA"],
    "WEST TEXAS GAS": ["WEST TEXAS"],
    "WILLIAMS": ["TRANSCONTINENTAL", "GULFSTREAM MANAGEMENT SERVICES", "MOUNTAINWEST", "NORTHWEST PIPELINE", "OVERTHRUST"],
    "WTGKS": ["WEST TEXAS"],
    "WWM": ["WHISTLER", "AGUA BLANCA"],
}
# Owners whose names in EPA's files aren't the ones they go by.
KNOWN_AS = {
    "BERKSHIRE HATHAWAY": "Berkshire Hathaway", "ENBRIDGE": "Enbridge", "MDU": "MDU Resources", "MSIP-SSCC": "Southern Star Central", "PG&E": "PG&E", "TALLGRASS": "Tallgrass", "TRANSCANADA": "TC Energy", "THE WILLIAMS": "Williams",
}
# What owners call their lines for short → the line.
SHORT = {
    "CIG": "COLORADO INTERSTATE", "EEC": "ELBA EXPRESS", "EPNG": "EL PASO", "FGT": "FLORIDA", "GCX": "GULF COAST EXPRESS", "KM TEJAS": "KINDER MORGAN TEXAS", "KMBP": "KINDER MORGAN TEXAS", "KMLP": "KINDER MORGAN LOUISIANA",
    "KMTP": "KINDER MORGAN TEXAS", "MEP": "MIDCONTINENT EXPRESS", "NFG": "NATIONAL FUEL SUPPLY", "NFGSC": "NATIONAL FUEL SUPPLY", "NGPL": "AMERICA", "OGT": "ONEOK", "OWT": "ONEOK WESTEX", "PG&E": "PACIFIC ELECTRIC", "PHP": "PERMIAN HIGHWAY", "SESH": "SOUTHEAST SUPPLY HEADER",
    "SGP": "SIERRITA", "SNG": "SOUTHERN", "TGP": "TENNESSEE", "TRANSCO": "TRANSCONTINENTAL", "WIC": "WYOMING INTERSTATE", "WTX": "ONEOK WESTEX",
}
# The older list has some stations under their owner's name and not their line's: that name → the owner in EPA's.
AT_LARGE = {"KINDER MORGAN": "KINDER MORGAN", "TC": "TRANSCANADA", "TALLGRASS INTERSTATE": "TALLGRASS", "ENABLE MIDSTREAM": "ENERGY TRANSFER", "ETC TEXAS": "ENERGY TRANSFER", "MIDSHIP": "CHENIERE"}
# Two names of one company's lines, where a list may use either.
ALSO = {"COLUMBIA GULF": "GULF XPRESS", "GULF SOUTH": "GULF CROSSING", "MOUNTAINWEST": "OVERTHRUST"}

# From FERC's certificate for the Mountain Valley Pipeline (CP16-10, 13 October 2017): name, miles from its north end, horsepower.
PERMITTED = {"MOUNTAIN VALLEY": [("Bradshaw", 2.7, 89600), ("Harris", 77.4, 41000), ("Stallworth", 154.5, 41000)]}

STATES = "AL AR AZ CA CO CT DE FL GA IA ID IL IN KS KY LA MA MD ME MI MN MO MS MT NC ND NE NH NJ NM NV NY OH OK OR PA RI SC SD TN TX UT VA VT WA WI WV WY".split()
# Words in a station's name that don't tell it from another.
PLAIN = set("COMPRESSOR COMPRESSION COMPRESSORS STATION STATIONS CS CMP STN STA GAS PLANT TRAN BOOSTER MAINLINE CREEK COUNTY PARISH THE AND OF NORTH SOUTH EAST WEST".split())
# A station that runs, under the name it had as a plan, by its town.
CALLED = {"OWT CS Future Site Compressor Station": "South Plains"}


def owned(parents):
    """The lines that a station's owners run."""
    said = re.sub(r"^THE ", "", parents.upper().strip())
    found = []
    for part in re.split(r";\s*", said):
        part = re.sub(r"^THE ", "", part)
        found += [line for owner, lines in OWNERS.items() if part.startswith(owner) for line in lines]
    return list(dict.fromkeys(found))


def named(name, lines):
    """Which of its owners' lines a station's name says it is on, or ""."""
    said = " ".join(re.sub(r"[^A-Z0-9& ]", " ", name.upper()).split())
    for short, line in SHORT.items():
        if re.search(rf"(^|\b){re.escape(short)}\b", said):
            return line
    first = said.split()
    for n in range(min(len(first), 7), 0, -1):
        if (line := key(" ".join(first[:n]))) in lines:
            return line
        # A line's name cut short, if no other of its owner's begins that way.
        if " " in line and len(longer := [other for other in lines if other.startswith(line + " ")]) == 1:
            return longer[0]
    return ""


def words(name):
    """The words and numbers that tell a station from its company's others."""
    apart = re.sub(r"(?<=\d)(?=[A-Z])|(?<=[A-Z])(?=\d)", " ", name.upper())
    found = {w.lstrip("0") for w in re.sub(r"[^A-Z0-9 ]", " ", apart).split()}
    return {w for w in found if w and w not in PLAIN and w not in STATES and w not in SHORT and (len(w) > 1 or w.isdigit())}


def written(word):
    """A word of a name in capitals, as a person would write it."""
    if re.search(r"\d", word) or not re.search("[AEIOUY]", word) and word != "MCKNIGHT":
        return {"PLT": "Plant"}.get(word, word)
    return word.lower() if word in ("OF", "AND", "AT") else "-".join(re.sub("^Mc([a-z])", lambda m: "Mc" + m[1].upper(), p.capitalize()) for p in word.split("-"))


def bare(s):
    """A name without the words that only say it is a compressor station."""
    s = re.sub(r"\b(COMPRESSOR|CMP|COMPR)\s+(STATION|STN|STA)\b\.?|\bC/S\b|\bCS\b(?!\s*#?\d)", " ", s, flags=re.I)
    s = re.sub(r"\b(STATION|CS)\s*#?\s*0*(\d)", r"Station \2", s, flags=re.I)
    s = re.sub(r"(?<=\w)\s+STATION\s*$", "", s, flags=re.I)
    return re.sub(r"\s+([,.;)])", r"\1", " ".join(s.split())).strip(" ,-:")


def said(name, line=""):
    """A station's own name, without its company, its state or what kind of thing it is."""
    s = " ".join(name.split())
    s = re.sub(r"\s*\((Tran|Tran\.|Trans)\)\s*$", "", s, flags=re.I)
    s = re.sub(r"\s*\([^)]*(Parish|County|Enterprise)[^)]*\)?\s*$", "", s, flags=re.I)
    s = re.sub(rf"[ ,]+({'|'.join(STATES)})$", "", s)
    s = re.sub(r"[ ,]+(LLC|L\.L\.C\.|LP|L\.P\.|INC\.?)$", "", s, flags=re.I)
    whole, parts = s, re.split(r"\s+-\s+|\s*-\s+|\s+-|:\s+", s)
    if len(parts) > 1 and (line and line.startswith(key(parts[0])) or parts[0].upper() in SHORT or re.search(r"\b(ENERGY|GAS|CORPORATION|COMPANY)\b", parts[0].upper())):
        s = " - ".join(parts[1:])
    else:
        first = s.split()
        for n in range(min(len(first) - 1, 7), 0, -1):
            if " ".join(first[:n]).upper() in SHORT or (line and key(" ".join(first[:n])) == line and (n > 1 or first[0].upper() != line)):
                s = " ".join(first[n:])
                break
    s = re.sub(r"^(LP|GP|LLC|CO|COMPANY|TRANSMISSION|PIPELINE)\b[ ,]*", "", s, flags=re.I)
    s = re.sub(r"^\(([^()]*)\)?$", r"\1", bare(s)) or bare(whole)
    # In a name that isn't all in capitals, a word in them may stand for something, unless it is long and can be said.
    return " ".join(written(w) if s.isupper() or w.isupper() and w.isalpha() and len(w) > 3 else w for w in s.split())


def goes_by(owners):
    """The first of a station's owners, by the name it goes by."""
    first = re.split(r"\s*\([\d.]+%\)", owners)[0]
    return next((name for begins, name in KNOWN_AS.items() if first.upper().startswith(begins)), first)


def epa(sources, year=YEAR):
    """The transmission stations of the lower 48 that report to EPA. Read by name, so that no address comes along."""
    with open(f"{sources}/epa-ghgrp/transmission-compression-{year}.json") as f:
        places = json.load(f)
    with open(f"{sources}/epa-ghgrp/overview-{year}.json") as f:
        power = {r["facility_id"]: (r["compressor_power_rating"], r["number_of_compressors"]) for r in json.load(f)}
    out = []
    for r in places:
        if r["state"] in ("AK", "HI"):
            continue
        hp, units = power.get(r["facility_id"], (None, None))
        lines = owned(r["parent_company"] or "")
        line = named(r["facility_name"], lines)
        # Its own line by either name, and none of its owners' others where its name says which it is on.
        lines = [line, *(b for a, b in ALSO.items() if a == line)] if line else lines
        out.append({"name": r["facility_name"], "owners": r["parent_company"] or "", "at": (r["longitude"], r["latitude"]), "hp": hp if hp and hp > 0 else None, "units": units if units and units > 0 else None,
                    "line": line, "lines": lines, "state": r["state"]})
    return out


def once(rows):
    """The older list without the stations that it has already: one company's, with the same power and units, and no word in one's name that
    the other's hasn't. Two numbered stations of one place both stay, and so do any whose power isn't given."""
    at, told, out = [albers(*s["at"]) for s in rows], [words(s["name"]) for s in rows], []
    for i, s in enumerate(rows):
        same = lambda n: all(s[k] == rows[n][k] for k in ("key", "hp", "units")) and (told[i] <= told[n] or told[n] <= told[i])
        if not (s["hp"] and told[i] and any(told[n] and same(n) and math.dist(at[i], at[n]) < AGAIN for n in out)):
            out.append(i)
    return [rows[i] for i in out]


def paired(new, old):
    """Which station of the older list each of EPA's is: {number in `new`: number in `old`}. Each is taken once, the nearest first.

    Several companies have stations side by side where their lines meet, often under the name of the same town. So two records are one
    station only if the company is the same too, or if that is all that differs and they have the same power."""
    a, b = (np.array([albers(*s["at"]) for s in rows]).reshape(-1, 2) for rows in (new, old))
    tree, found = cKDTree(b), []
    told, on = [words(s["name"]) for s in old], [named(s["name"], ()) for s in old]
    for i, s in enumerate(new):
        mine, owners = words(s["name"]), s["owners"].upper()
        for n in tree.query_ball_point(a[i], REACH):
            o, far = old[n], float(np.hypot(*(a[i] - b[n])))
            whose = {on[n]} if on[n] else {o["key"], o["owner"]}
            kin = bool(whose & set(s["lines"])) or (o["owner"] in ("", o["key"]) and AT_LARGE.get(o["key"], "none") in owners)
            alike = bool(mine & told[n])
            even = bool(s["hp"] and o["hp"]) and 0.9 < s["hp"] / o["hp"] < 1.1
            if kin and (alike or far <= CLOSE) or alike and even and far <= CLOSE:
                found.append((not kin, far - (REACH if alike else 0), i, n))
    pairs, taken = {}, set()
    for *_, i, n in sorted(found):
        if i not in pairs and n not in taken:
            pairs[i] = n
            taken.add(n)
    return pairs


def along(line, distance):
    """The place so many miles from the first end of a line."""
    left = distance
    for p, q in zip(line, line[1:]):
        step = miles(p[:2], q[:2])
        if step >= left:
            return between(p[:2], q[:2], left / step if step else 0)
        left -= step
    raise ValueError(f"the line ends {left:.1f} miles short of {distance}")


def everything(sources, routes):
    """The older list as `facts.stations` reads it, with EPA's power where it has the station, and then the stations it lacks. `routes` are the
    lines, north end first, that stations are placed on by the mile: {company: points}."""
    old, new = once(facts.stations(sources)), epa(sources)
    pairs = paired(new, old)
    out = [{**s, "lines": [s["key"], s["owner"]], "reach": ON_LINE, "from": HIFLD, "said": s["name"].title(), "who": s["operator"]} for s in old]
    for i, n in pairs.items():
        # Where the older list has the wrong company or place for it, so that it is on no line, EPA's are tried.
        out[n]["or"] = {"at": new[i]["at"], "lines": new[i]["lines"], "reach": NAMED if new[i]["line"] else OWNED, "line": new[i]["line"]}
        if new[i]["hp"]:
            out[n] |= {"hp": new[i]["hp"], "units": new[i]["units"], "from": BOTH}
    for i, s in enumerate(new):
        if i not in pairs:
            out.append({**s, "reach": NAMED if s["line"] else OWNED, "from": EPA, "said": CALLED.get(s["name"]) or said(s["name"], s["line"]), "who": goes_by(s["owners"])})
    for company, rows in PERMITTED.items():
        for name, mile, hp in rows if company in routes else ():
            out.append({"at": along(routes[company], mile), "hp": hp, "units": None, "line": company, "lines": [company], "reach": ON_LINE, "from": FERC, "said": name, "who": company.title() + " Pipeline"})
    return out
