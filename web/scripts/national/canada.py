"""What Canada's pipelines carried past their reported points: python3 -B web/scripts/national/canada.py TWIN [OUT]

The Canada Energy Regulator publishes each large pipeline's throughput at its key points, daily for gas and monthly for
liquids, with the way it flowed. This averages one calendar year at every point that has a place on the map. The figures
are the regulator's own, only averaged; the flow solver doesn't use them.

Contains information licensed under the Open Government Licence - Canada.
"""
import calendar
import csv
import glob
import hashlib
import json
import os
import sys
from collections import defaultdict

YEAR = 2025
VOLUME = "Throughput (1000 m3/d)"
# Files whose liquid isn't crude oil. The rest are gas, or crude unless the product's own name says otherwise.
LIQUIDS = {"cochin": "hgl", "southern-lights": "hgl"}
GAS = {"alliance", "brunswick", "foothills", "mnp", "ngtl", "suffield", "tcpl-mainline", "tqm", "westcoast"}
# The regulator's names for two systems, said the way their owners say them.
SYSTEMS = {"Westcoast or BC Pipeline system": "BC Pipeline", "TransCanada (TC) Canadian Mainline pipeline": "TC Canadian Mainline", "Enbridge Canadian Mainline system": "Enbridge Mainline"}
POINTS = {"Border": "Alliance’s border crossing", "International boundary at or near Haskett, Manitoba": "Haskett, Manitoba", "Baileyville, Ma. / St. Stephen N.B.": "St. Stephen, New Brunswick", "ex-Gretna": "Gretna", "ex-Cromer": "Cromer", "Cromer/Regina": "Cromer", "Into-Sarnia": "Sarnia", "North": "Suffield North", "South": "Suffield South", "Eastern Triangle - Parkway Deliveries": "Parkway deliveries", "Eastern Triangle - Parkway Receipts": "Parkway receipts", "Eastern Triangle - NOL Receipts": "Northern Ontario Line receipts", "Huntingdon Export": "Huntingdon", "FortisBC Lower Mainland": "FortisBC"}


def rows(folder):
    """Every row of every file that still has the checksum it was captured with."""
    for path in sorted(glob.glob(f"{folder}/[a-z]*-throughput-and-capacity.csv")):
        name = os.path.basename(path)
        if name.startswith("archived-"):
            continue
        with open(path, "rb") as f:
            raw = f.read()
        with open(path + ".source.json") as f:
            if hashlib.sha256(raw).hexdigest() != json.load(f)["sha256"]:
                raise ValueError(f"{name} isn't the file that was captured")
        for row in csv.DictReader(raw.decode("utf-8-sig").splitlines()):
            yield name.removesuffix("-throughput-and-capacity.csv"), {k: (v or "").strip() for k, v in row.items() if k}


def place(row):
    """Longitude and latitude, or None. One file leaves the minus off its longitudes, and all of Canada lies west."""
    if not row["Latitude"] or not row["Longitude"]:
        return None
    return -abs(float(row["Longitude"])), float(row["Latitude"])


def layer(system, product):
    if system in GAS:
        return "gas"
    return "products" if "refined" in product else LIQUIDS.get(system, "crude")


def points(source, year=YEAR):
    """The year's average at each point and way of flow. A point with some months of a flow missing is left out whole: half
    its story would read as all of it. A flow with nothing reported all year is not one."""
    sums, months, counts, about = defaultdict(float), defaultdict(set), defaultdict(int), {}
    for system, row in source:
        if row["Year"] != str(year) or (at := place(row)) is None:
            continue
        product = row.get("Product", "")
        key = (system, at, row["Key Point"], row["Direction Of Flow"], row["Trade Type"], product)
        about[key] = (row["Company"], row["Pipeline"])
        if row[VOLUME]:
            sums[key] += float(row[VOLUME])
            months[key].add(int(row["Month"]))
            counts[key] += 1
    whole = {True: 365 + calendar.isleap(year), False: 12}
    broken = {k[:2] for k, n in counts.items() if len(months[k]) < 12 or n != whole[k[0] in GAS]}
    made = {}
    for key in sorted(counts):
        if key[:2] in broken:
            continue
        system, at, point, direction, trade, product = key
        company, pipeline = about[key]
        p = made.setdefault(key[:2], {"names": [], "system": SYSTEMS.get(pipeline, pipeline), "company": company.split(" on behalf of ")[0].split(" as general partner")[0], "layer": "", "lon": at[0], "lat": at[1], "flows": []})
        name = POINTS.get(point, point)
        if name not in p["names"]:
            p["names"].append(name)
        volume = sums[key] / counts[key]
        if volume >= 0.05:  # under a twentieth of a thousand cubic metres a day is nothing at all
            p["flows"].append({"at": name, "way": direction, "trade": trade, "product": product, "layer": layer(system, product), "volume": round(volume, 1)})
    out = []
    for p in made.values():
        if not p["flows"]:
            continue
        names = p.pop("names")
        if len(names) == 1:
            for f in p["flows"]:
                del f["at"]
        p["flows"].sort(key=lambda f: -f["volume"])
        p["layer"] = p["flows"][0]["layer"]  # a point is drawn as what it carries most of
        out.append({"name": " and ".join(names), **p})
    return out, sorted({f"{k[0]}: {b[2]}" for k in broken for b in about if b[:2] == k})


def main(twin, out):
    found, left = points(rows(f"{twin}/sources/cer"))
    body = {
        "attribution": "Canada Energy Regulator. Contains information licensed under the Open Government Licence – Canada.",
        "license": "https://open.canada.ca/en/open-government-licence-canada",
        "source": "https://open.canada.ca/data/en/dataset/dc343c43-a592-4a27-8ee7-c77df56afb34",
        "year": YEAR,
        "unit": "thousand cubic metres a day, average over the year",
        "points": found,
    }
    with open(f"{out}/canada.json", "w") as f:
        json.dump(body, f, separators=(",", ":"), ensure_ascii=False)
    print(json.dumps({"points": len(found), "flows": sum(len(p["flows"]) for p in found), "left out, months missing": left, "bytes": os.path.getsize(f"{out}/canada.json")}, indent=1, ensure_ascii=False))


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, "../../data/national"))
