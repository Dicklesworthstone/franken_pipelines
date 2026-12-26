"""The plants on the map. Needs none of the source files, but with NATIONAL_TWIN and NATIONAL_SOURCES set to where they are, it also
holds the shipped file to them record by record."""
import gzip
import json
import os
import re
import sqlite3
import tempfile
import unittest
import zipfile
from unittest.mock import patch

import facts
import fit
import sites
from network import albers

HERE = os.path.dirname(os.path.abspath(__file__))
TWIN, SOURCES = os.environ.get("NATIONAL_TWIN"), os.environ.get("NATIONAL_SOURCES")
PRIVATE = {"ADDRESS": "12 EXAMPLE STREET", "TELEPHONE": "(555) 555-0100", "ZIP": "74023"}


def shipped():
    with gzip.open(f"{HERE}/../../data/national/sites.json.gz") as f:
        return json.load(f)


class Folder(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        self.home = home.name

    def write(self, name, *records):
        with open(f"{self.home}/{name}", "w") as f:
            json.dump({"features": [{"attributes": r} for r in records]}, f)


class Names(unittest.TestCase):
    def test_a_name_is_written_as_a_person_would(self):
        for source, said in (
            ("SPRAGUE OPERATING RESOURCES LLC - BRIDGEPORT", "Sprague Operating Resources, Bridgeport"),
            ("SFPP, LP PHOENIX TERMINAL", "SFPP Phoenix Terminal"),
            ("IES DOWNSTREAM LLC -KAHULUI TERMINAL", "IES Downstream, Kahului Terminal"),
            ("LONE STAR NGL MONT BELVIEU LP", "Lone Star NGL Mont Belvieu"),
            ("SABINE PASS LNG, L.P. (Cheniere)", "Sabine Pass LNG (Cheniere)"),
            ("THE NARRAGANSETT ELECTRIC COMPANY D/B/A RHODE ISLAND ENERGY", "Rhode Island Energy"),
            ("MCKEE", "McKee"),
            ("MC COOL JUNCTION", "McCool Junction"),
            ("LA JUNTA", "La Junta"),
            ("ROCKY HILL, CT", "Rocky Hill, CT"),
            ("Aux Sable Liquid Products", "Aux Sable Liquid Products"),
            ("NOT AVAILABLE", ""),
            (None, ""),
        ):
            self.assertEqual(sites.called(source), said)


class Kinds(Folder):
    def tank(self, **more):
        return {"NAME": "EXAMPLE TERMINAL", "OPERATOR": "NOT AVAILABLE", "OWNER": "EXAMPLE OIL CO", "CITY": "CUSHING", "STATE": "OK", "STATUS": "IN SERVICE", "TYPE": "BULK TERMINAL", "COMMODITY": "CRUDE, REFINED", "CAPACITY": 1000, "LATITUDE": 35.9, "LONGITUDE": -96.7, "POSREL": "WITHIN 40 FEET", **{f"{w}_{d}": "NO" for w in ("PIPE", "MARINE", "RAIL", "TRUCK") for d in ("IN", "OUT")}, **PRIVATE, **more}

    def test_a_tank_farm_keeps_what_it_holds_and_never_its_address_or_telephone(self):
        self.write("terminals-us-0.json", self.tank(PIPE_IN="YES", TRUCK_OUT="YES"), self.tank(STATUS="DISMANTLED"), self.tank(TYPE="LNG TERMINAL"), self.tank(STATE="GM"))
        self.write("terminals-us-1.json", self.tank(CAPACITY=95_000_000), self.tank(CAPACITY=-999), self.tank(CAPACITY=0.8), self.tank(TYPE="LPG TERMINAL", COMMODITY="REFINED", POSREL="NOTIONAL"))
        got = sites.tanks(self.home)
        self.assertEqual((got.listed, len(got.kept), sum(got.left.values())), (8, 5, 3))
        first = got.kept[0]
        x, y = albers(-96.7, 35.9)
        self.assertEqual({k: first[k] for k in ("name", "company", "town", "size", "holds", "ways", "known", "x", "y")}, {"name": "Example Terminal", "company": "Example Oil Co", "town": "Cushing", "size": 1000, "holds": "cf", "ways": "pt", "known": sites.PLANT, "x": round(x / 10), "y": round(y / 10)})
        self.assertEqual([k["size"] for k in got.kept[1:4]], [None, None, None])
        self.assertEqual((got.kept[4]["holds"], got.kept[4]["known"]), ("l", sites.MILE))
        self.assertNotRegex(json.dumps(got.columns({})), r"(?i)street|555|74023")

    def test_a_pump_station_must_be_working_and_move_oil_or_fuel(self):
        pump = {"NAME": "EXAMPLE PUMP STATION", "OPERATOR": "EXAMPLE PIPELINE LLC", "OWNER": "", "CITY": "HEFLIN", "STATE": "AL", "STATUS": "ACTIVE", "COMMODITY": "CRUDE, NGL", "LATITUDE": 33.6, "LONGITUDE": -85.5, "POSREL": "WITHIN 40 FEET", **PRIVATE}
        self.write("pumps-us-0.json", pump, {**pump, "STATUS": "INACTIVE"}, {**pump, "COMMODITY": "LIQUID CO2"}, {**pump, "NAME": "MS"})
        got = sites.pumps(self.home)
        self.assertEqual([(k["name"], k["company"], k["holds"]) for k in got.kept], [("Example", "Example Pipeline", "cl"), ("Heflin", "Example Pipeline", "cl")])
        self.assertEqual(sum(got.left.values()), 2)

    def test_a_plant_with_no_real_place_stops_the_build(self):
        self.write("crude-rail-00.json", {"Site_Name": " ", "CITY": " ", "STATE": " ", "HANDLING": " ", "LONGITUDE": 0, "LATITUDE": 0})
        with self.assertRaises(ValueError):
            sites.rail(self.home)
        with self.assertRaises(FileNotFoundError):
            sites.reserve(self.home)

    def test_the_largest_come_first_and_an_empty_column_is_left_out(self):
        got = sites.Listing("A list", 2024)
        got.keep("Small", "One", "TX", (-95, 30), size=1, took=None)
        got.keep("Large", "One", "TX", (-95, 31), size=2, took=None)
        got.keep("Unsized", "", "TX", (-95, 32), took=None)
        companies = {}
        columns = got.columns(companies)
        self.assertEqual((columns["name"], columns["size"], columns["company"]), (["Large", "Small", "Unsized"], [2, 1, None], [0, 0, -1]))
        self.assertNotIn("took", columns)
        self.assertEqual(list(companies), ["One"])


class Chilled(Folder):
    """LNG plants, whose reports give a ZIP code and no position."""

    def setUp(self):
        super().setUp()
        self.write("lng-terminals-0.json", *({"NAME": n, "OWNER": "EXAMPLE LNG", "LATITUDE": 29.75, "LONGITUDE": -93.87, "POSREL": "WITHIN 40 FEET", "CURRENTCAP": 1} for n in (*sites.TERMINAL.values(), *sites.BEYOND)))
        areas = {}
        for kind, home, name in sites.NAMED.values():
            areas.setdefault(kind, []).append(f"{home}\t1\t{name}\t40.5\t-80.5")
        for kind, rows in areas.items():
            self.gazetteer(f"{kind}-gazetteer.zip", "USPS\tGEOID\tNAME\tINTPTLAT\tINTPTLONG   ", rows)
        self.gazetteer("zip-centers.zip", "GEOID\tINTPTLAT\tINTPTLONG  ", ["46371\t41.6\t-86.7"])
        os.mkdir(f"{self.home}/study")
        db = sqlite3.connect(f"{self.home}/study/Power.sqlite")
        db.execute("CREATE TABLE plants (year, plant_name, longitude, latitude)")
        db.execute("INSERT INTO plants VALUES (?, 'Elm Road Generating Station', '-87.8', '42.8')", (facts.YEAR,))
        db.commit()
        db.close()

    def gazetteer(self, name, head, rows):
        with zipfile.ZipFile(f"{self.home}/{name}", "w") as z:
            z.writestr("list.txt", "\n".join([head, *rows]))

    def made(self, *reports):
        base = {"LNG_FACILITY_ID": "1", "FACILITY_NAME": "EXAMPLE LNG PLANT", "PARTA2NAMEOFCOMP": "EXAMPLE GAS CO", "FACILITY_STATE": "IN", "FACILITY_ZIP_CODE": "46371-0001", "FACILITY_STATUS": "In Service", "TYPE_OF_FACILITY": "Peak Shaving", "FUNCTION_OF_FACILITY": "Storage w/ Both", "LIQUEFACTION_RATE": "12", "TOTAL_CAPACITY_MMCF": "400", "TOTAL_CAPACITY_BBLS": "1,160,000", "NO_OF_LNG_TANKS": "2", "IN_SERVICE_SINCE": "9/1/1974"}
        with patch.object(facts, "table", lambda archive, member: [{**base, **r} for r in reports]):
            return sites.lng(self.home, self.home)

    def test_a_plant_with_only_a_zip_code_says_so_and_a_terminal_stands_where_it_is(self):
        got = self.made({}, {"LNG_FACILITY_ID": "10721", "TYPE_OF_FACILITY": "Base Load", "FUNCTION_OF_FACILITY": "Marine Terminal - Both"}, {"LNG_FACILITY_ID": "10821", "FACILITY_ZIP_CODE": ""})
        peak, big, town = got.kept[:3]
        x, y = albers(-86.7, 41.6)
        self.assertEqual((peak["known"], peak["x"], peak["y"], peak["role"], peak["size"], peak["since"]), (sites.TOWN, round(x / 10), round(y / 10), "peak", 1160000, 1974))
        self.assertEqual((big["known"], big["role"]), (sites.PLANT, "both"))
        self.assertEqual(town["known"], sites.TOWN)
        self.assertNotIn("46371", json.dumps(got.columns({})))

    def test_each_plant_is_told_by_what_it_does(self):
        marine = {"LNG_FACILITY_ID": "10721", "FUNCTION_OF_FACILITY": "Marine Terminal - Import", "TYPE_OF_FACILITY": "Base Load"}
        got = self.made({**marine, "LIQUEFACTION_RATE": "0"}, {**marine, "TOTAL_CAPACITY_MMCF": "0"}, {"LNG_FACILITY_ID": "10394", "TYPE_OF_FACILITY": "Base Load"}, {"TYPE_OF_FACILITY": "Satellite", "LIQUEFACTION_RATE": "0"}, {"TYPE_OF_FACILITY": "Other"})
        self.assertEqual([k["role"] for k in got.kept[:5]], ["import", "export", "both", "store", "makes"])
        self.assertEqual([k["name"] for k in got.kept[5:]], [said for said, *_ in sites.BEYOND.values()])

    def test_what_is_shut_or_on_wheels_is_left_out_and_counted(self):
        got = self.made({"FACILITY_STATUS": "Retired"}, {"TYPE_OF_FACILITY": "Mobile/Temporary"}, {"FACILITY_NAME": " "})
        self.assertEqual((got.listed, sum(got.left.values()), len(got.kept)), (5, 2, 3))


class Shipped(unittest.TestCase):
    def test_every_record_is_kept_or_left_out_for_a_reason(self):
        for kind, k in shipped()["kinds"].items():
            self.assertEqual(k["count"], k["listed"] - sum(k["left"].values()), kind)
            for name, column in k.items():
                if isinstance(column, list):
                    self.assertEqual(len(column), k["count"], f"{kind} {name}")

    @unittest.skipUnless(TWIN and SOURCES, "NATIONAL_TWIN and NATIONAL_SOURCES don't say where the sources are")
    def test_the_file_is_what_the_sources_make_and_each_count_is_the_sources_own(self):
        with tempfile.TemporaryDirectory() as out, patch("builtins.print"):
            sites.main(TWIN, SOURCES, out)
            with gzip.open(f"{out}/sites.json.gz") as f:
                self.assertEqual(json.load(f), shipped())
        kinds = shipped()["kinds"]
        records = {kind: list(sites.features(SOURCES, pattern)) for kind, pattern in (("tanks", "terminals-us-*.json"), ("pumps", "pumps-us-*.json"), ("refineries", "refineries-us-*.json"), ("processing", "gas-plants-*.json"), ("crackers", "crackers-*.json"), ("rail", "crude-rail-0*.json"), ("reserve", "spr-*.json"))}
        for kind, found in records.items():
            self.assertEqual(kinds[kind]["listed"], len(found), kind)
        with sqlite3.connect(f"file:{TWIN}/study/Power.sqlite?mode=ro&immutable=1", uri=True) as db:
            self.assertEqual(kinds["power"]["listed"], db.execute("SELECT count(*) FROM sites WHERE year = ? AND gas_mcf > 0", (facts.YEAR,)).fetchone()[0])
        reported = [r for r in facts.table(f"{TWIN}/sources/phmsagas_liquefied_natural_gas_2010_present.zip", f"LNG AR {facts.YEAR} Part B.csv") if r["FACILITY_NAME"].strip()]
        self.assertEqual(kinds["lng"]["listed"], len(reported) + len(sites.BEYOND))
        # The two kinds that the map had before are counted in its own files.
        with open(f"{HERE}/../../data/national/facts.json") as f:
            self.assertEqual(len(json.load(f)["stations"]), len(facts.stations(SOURCES)))
        head, _, _ = fit.unpack(f"{HERE}/../../data/national/months.bin.gz")
        self.assertEqual(len(head["stores"]), sum(s["state"] != "AK" and s["holds"] > 0 for s in facts.stores(TWIN)))
        # The addresses, telephone numbers and web sites the federal lists give, looked for anywhere in the text.
        text = json.dumps(shipped(), ensure_ascii=False).upper()
        for r in records["tanks"] + records["pumps"]:
            for key in ("ADDRESS", "TELEPHONE", "WEBSITE"):
                value = (r.get(key) or "").strip().upper()
                if re.search(r"\d", value) and len(value) > 7:
                    self.assertNotIn(value, text, key)


if __name__ == "__main__":
    unittest.main()
