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

    def workbook(self, name, head, *rows):
        """A workbook in the joint list's form: a title, the names of the columns, then the records. Words are kept apart, by number."""
        words, lines = [], []
        for i, row in enumerate((["A title"], head, *rows), 1):
            cells = []
            for letter, v in zip("ABCDEFGHIJKLMNOP", row):
                if isinstance(v, str):
                    cells.append(f'<c r="{letter}{i}" t="s"><v>{len(words)}</v></c>')
                    words.append(f"<si><r><t>{v[:2]}</t></r><r><t>{v[2:]}</t></r></si>")
                elif v is not None:
                    cells.append(f'<c r="{letter}{i}"><v>{v}</v></c>')
            lines.append(f'<row r="{i}">{"".join(cells)}</row>')
        os.makedirs(f"{self.home}/nacei", exist_ok=True)
        space = 'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"'
        with zipfile.ZipFile(f"{self.home}/nacei/{name}_NorthAmerica_201708.xlsx", "w") as z:
            z.writestr("xl/sharedStrings.xml", f"<sst {space}>{''.join(words)}</sst>")
            z.writestr("xl/worksheets/sheet1.xml", f"<worksheet {space}><sheetData>{''.join(lines)}</sheetData></worksheet>")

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


    def test_a_name_from_the_joint_list_is_too(self):
        for source, spanish, company, said in (
            ("Canadian Natural Resources Limited", False, True, "Canadian Natural Resources"),
            ("Vopak LNG Holding México, B.V. (60%)\nEnagas, S.A. (40%)", True, True, "Vopak LNG Holding México"),
            ("Repsol (75%) / Irving Oil (25%)", False, True, "Repsol"),
            ("ENERGÍA SAN LUIS DE LA PAZ, S. A. DE C. V.", True, True, "Energía San Luis de la Paz"),
            ("Energía Azteca Viii, S. De R. L. De C. V.", True, True, "Energía Azteca VIII"),
            ("Energia De Bc, S. De R.l. De C. V.", True, True, "Energia de BC"),
            ("Dow Chemical Canada ULC (Fort Saskatchewan)", False, True, "Dow Chemical Canada"),
            ("981405 Doris", False, False, "Doris"),
            ("1195714 Alberta Ltd.", False, True, "1195714 Alberta"),
            ("CPG Cd. Pemex", True, False, "CPG Ciudad Pemex"),
            ("Canaport", False, False, "Saint John LNG"),
            ("AEC Suffeild A2 Solution   Facility", False, False, "AEC Suffeild A2 Solution Facility"),
            (None, False, True, ""),
        ):
            self.assertEqual(sites.abroad(source, spanish, company), said)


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


class Joint(Folder):
    """The list that Canada, Mexico and the United States keep together."""

    HEAD = ["Country", "Facility Name", "Owner Name (Company)", "Operator Name", "Address", "Zip Code", "Latitude", "Longitude", "City (Site Name)", "State / Province / Territory"]

    def plant(self, *more, country="Canada", name="Example", at=(55, -118), company="Example Energy Ltd."):
        return [country, name, "Someone Else Inc.", company, "12 Example Street", "T0H 0A0", *at, "Hythe", {"Mexico": "Tabasco"}.get(country, "Alberta"), *more]

    def test_only_the_other_two_countries_are_read_and_never_an_address(self):
        self.workbook("NaturalGasProcessingPlants", [*self.HEAD, "Capacity (MMcf/d)"], self.plant(20.5), self.plant(20.5, country="United States"), self.plant(9, country="Mexico"))
        got = list(sites.joint(self.home, "NaturalGasProcessingPlants"))
        self.assertEqual([(r["Country"], r["Operator Name"], r["Capacity (MMcf/d)"]) for r in got], [("Canada", "Example Energy Ltd.", "20.5"), ("Mexico", "Example Energy Ltd.", "9")])
        self.assertNotRegex(json.dumps(got), "Street|T0H|Address|Zip")
        with self.assertRaises(FileNotFoundError):
            list(sites.joint(self.home, "Refineries"))

    def test_a_plant_says_its_country_and_source_and_one_listed_twice_is_kept_once(self):
        self.write("processing-us-0.json")
        self.workbook("NaturalGasProcessingPlants", [*self.HEAD, "Capacity (MMcf/d)"], self.plant(20.5), self.plant(20.5, at=(55.02, -118)), self.plant(20.5, at=(56, -118)), self.plant(99, at=(55.02, -118)))
        got = sites.beyond(sites.Listing("A list", 2024), self.home, "NaturalGasProcessingPlants", lambda r: {"size": float(r["Capacity (MMcf/d)"])})
        x, y = albers(-118, 55)
        self.assertEqual(got.kept[0], {"name": "Example", "company": "Example Energy", "state": "Alberta, Canada", "x": round(x / 10), "y": round(y / 10), "known": sites.MILE, "elsewhere": 1, "town": "Hythe", "size": 20.5})
        self.assertEqual(([k["size"] for k in got.kept], dict(got.left)), ([20.5, 20.5, 99], {"listed twice": 1}))
        self.assertEqual(got.columns({})["also"], [sites.JOINT])

    def test_what_makes_no_gasoline_is_called_what_it_is(self):
        self.write("refineries-us-0.json")
        head = [*self.HEAD, "Type", "Atmospheric Distillation (Mb/d)", "Catalytic Disintegration (Mb/d)"]
        self.workbook("Refineries", head, self.plant("Refinery", 142, 40), self.plant("Upgrader", 240.3, 0, name="Tar"), self.plant("Asphalt Refinery", 15.9, None, name="Road"), self.plant("Refinery", 115, 0, name=next(iter(sites.CONVERTED))))
        got = sites.refineries(self.home)
        self.assertEqual([(k["role"], k["size"], k["cracks"]) for k in got.kept[:3]], [(None, 142_000, 40_000), ("upgrader", 240_300, None), ("asphalt", 15_900, None)])
        self.assertEqual([k["name"] for k in got.kept[3:]], [name for name, *_ in sites.OPENED["refineries"]])
        self.assertEqual(sum(got.left.values()), 1)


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
        self.workbook("LNG_ImportExportTerminals", ["Country", "Terminal Name", "Owner Name (Company)", "Operator Name", "Latitude", "Longitude", "City (Site Name)", "State / Province / Territory", "Import / Export", "Regasification Capacity (Bcf/d)", "Storage Capacity (Mm³)"], ["Canada", "Canaport", "", "Repsol", 45.21, -65.98, "Saint John", "New Brunswick", "Import", 1.2, 0.46])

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
        self.assertEqual([k["name"] for k in got.kept[5:]], ["Northeast Gateway", "Saint John LNG", "LNG Canada"])
        self.assertEqual({k: got.kept[6][k] for k in ("role", "sends", "size", "tanks", "elsewhere")}, {"role": "import", "sends": 1200, "size": 2_890_000, "tanks": 3, "elsewhere": 2})
        self.assertEqual([a["source"] for a in got.also], ["HIFLD LNG terminals", sites.JOINT["source"], sites.LATER["source"]])

    def test_what_is_shut_or_on_wheels_is_left_out_and_counted(self):
        got = self.made({"FACILITY_STATUS": "Retired"}, {"TYPE_OF_FACILITY": "Mobile/Temporary"}, {"FACILITY_NAME": " "})
        self.assertEqual((got.listed, sum(got.left.values()), len(got.kept)), (5, 2, 3))


class Shipped(unittest.TestCase):
    def test_every_record_is_kept_or_left_out_for_a_reason(self):
        for kind, k in shipped()["kinds"].items():
            self.assertEqual(k["count"], k["listed"] - sum(k["left"].values()), kind)
            for name, column in k.items():
                if isinstance(column, list) and name != "also":
                    self.assertEqual(len(column), k["count"], f"{kind} {name}")

    def test_a_plant_is_a_whole_refinery_only_if_it_distils_crude_and_has_a_unit_to_make_fuel_of_it(self):
        units = dict.fromkeys((*sites.MAKING, "Atmos__Crude_Dist"))
        self.assertEqual(sites.works({**units, "Hydro_Cracking": 43}), "finishing")
        self.assertEqual(sites.works({**units, "Atmos__Crude_Dist": 16, "Hydro_Cracking": "0"}), "simple")
        self.assertIsNone(sites.works({**units, "Atmos__Crude_Dist": 16, "Catalytic_Reforming": 5.2}))
        k = shipped()["kinds"]["refineries"]
        home = [(k["role"][i], k["size"][i]) for i, e in enumerate(k["elsewhere"]) if not e]
        self.assertEqual([sum(r == role for r, _ in home) for role in ("finishing", "simple", None)], [5, 23, 104])
        self.assertTrue(all((size is None) == (role == "finishing") for role, size in home))

    def test_a_gas_store_in_canada_says_what_the_list_does_and_a_nought_is_no_figure(self):
        k = shipped()["kinds"]["stores"]
        at = {name: {c: k[c][i] for c in ("state", "size", "gives", "role", "known")} for i, name in enumerate(k["name"])}
        self.assertEqual(at["AECO Suffield"], {"state": "Alberta, Canada", "size": 83_500, "gives": 1801, "role": "field", "known": sites.MILE})
        self.assertEqual(at["Dimsdale"], {"state": "Alberta, Canada", "size": 83_943, "gives": None, "role": "field", "known": sites.MILE})
        self.assertEqual(at["Regina"]["role"], "salt")
        self.assertIsNone(at["Tipperary - Goderich"]["role"])
        self.assertEqual({name for name, s in at.items() if s["size"] is None}, {"Heritage", "St. Clair 7-A-XI"})
        self.assertNotIn(0, k["size"] + k["gives"])

    @unittest.skipUnless(TWIN and SOURCES, "NATIONAL_TWIN and NATIONAL_SOURCES don't say where the sources are")
    def test_the_file_is_what_the_sources_make_and_each_count_is_the_sources_own(self):
        with tempfile.TemporaryDirectory() as out, patch("builtins.print"):
            sites.main(TWIN, SOURCES, out)
            with gzip.open(f"{out}/sites.json.gz") as f:
                self.assertEqual(json.load(f), shipped())
        kinds = shipped()["kinds"]
        records = {kind: list(sites.features(SOURCES, pattern)) for kind, pattern in (("tanks", "terminals-us-*.json"), ("pumps", "pumps-us-*.json"), ("refineries", "refineries-us-*.json"), ("processing", "gas-plants-*.json"), ("crackers", "crackers-*.json"), ("rail", "crude-rail-0*.json"), ("reserve", "spr-*.json"))}
        # The joint list, record by record: each kept plant is at the place of one, and together they can do what the records say.
        books = {"refineries": ("Refineries", "Atmospheric Distillation (Mb/d)", 1000, "size"), "processing": ("NaturalGasProcessingPlants", "Capacity (MMcf/d)", 1, "size"), "power": ("PowerPlantsAllGE100MW", "Natural Gas (MW)", 1, "mw"), "lng": ("LNG_ImportExportTerminals", "Regasification Capacity (Bcf/d)", 1000, "sends"), "stores": ("NaturalGasUndergroundStorage", "Working Gas Capacity (MMcf)", 1, "size")}
        joint = {kind: list(sites.joint(SOURCES, name)) for kind, (name, *_) in books.items()}
        dropped = {"refineries": 115_000, "processing": 8.83, "power": 0, "lng": 0, "stores": 0}
        for kind, (_, column, unit, ours) in books.items():
            k, n = kinds[kind], kinds[kind]["also"].index(sites.JOINT) + 1
            here = [i for i, e in enumerate(k["elsewhere"]) if e == n]
            places = {tuple(round(v / 10) for v in albers(float(r["Longitude"]), float(r["Latitude"]))) for r in joint[kind]}
            self.assertLessEqual({(k["x"][i], k["y"][i]) for i in here}, places, kind)
            total = sum(float(r[column] or 0) for r in joint[kind] if r.get("Facility Name") not in sites.ASTRAY) * unit
            self.assertAlmostEqual(sum(k[ours][i] or 0 for i in here), total - dropped[kind], delta=0.001 * total, msg=kind)
        self.assertEqual({kind: sum(e == kinds[kind]["also"].index(sites.JOINT) + 1 for e in kinds[kind]["elsewhere"] if e) for kind in books}, {"refineries": 26, "processing": 726, "power": 109, "lng": 4, "stores": 57})
        self.assertEqual(kinds["stores"]["listed"], len(joint["stores"]))
        for kind, found in records.items():
            self.assertEqual(kinds[kind]["listed"], len(found) + len(joint.get(kind, [])) + len(sites.OPENED.get(kind, [])), kind)
        with sqlite3.connect(f"file:{TWIN}/study/Power.sqlite?mode=ro&immutable=1", uri=True) as db:
            self.assertEqual(kinds["power"]["listed"] - len(joint["power"]), db.execute("SELECT count(*) FROM sites WHERE year = ? AND gas_mcf > 0", (facts.YEAR,)).fetchone()[0])
        reported = [r for r in facts.table(f"{TWIN}/sources/phmsagas_liquefied_natural_gas_2010_present.zip", f"LNG AR {facts.YEAR} Part B.csv") if r["FACILITY_NAME"].strip()]
        self.assertEqual(kinds["lng"]["listed"], len(reported) + len(sites.BEYOND) + len(joint["lng"]) + len(sites.OPENED["lng"]))
        # The two kinds that the map had before are counted in its own files.
        with open(f"{HERE}/../../data/national/facts.json") as f:
            self.assertGreater(len(json.load(f)["stations"]), len(facts.stations(SOURCES)))  # test_stations.py counts them one by one
        head, _, _ = fit.unpack(f"{HERE}/../../data/national/months.bin.gz")
        self.assertEqual(len(head["stores"]), sum(s["state"] != "AK" and s["holds"] > 0 for s in facts.stores(TWIN)))
        # The addresses, telephone numbers and web sites the federal lists give, looked for anywhere in the text.
        text = json.dumps(shipped(), ensure_ascii=False).upper()
        with patch.object(sites, "UNREAD", re.compile("(?!)")):
            whole = [r for name, *_ in books.values() for r in sites.joint(SOURCES, name)]
        written = {v.strip().upper() for r in whole for k, v in r.items() if re.search("Address|Zip", k) and re.search(r"\d", v) and len(v) > 5}
        self.assertGreater(len(written), 50)
        self.assertEqual([v for v in written if v in text], [])
        for r in records["tanks"] + records["pumps"]:
            for key in ("ADDRESS", "TELEPHONE", "WEBSITE"):
                value = (r.get(key) or "").strip().upper()
                if re.search(r"\d", value) and len(value) > 7:
                    self.assertNotIn(value, text, key)


if __name__ == "__main__":
    unittest.main()
