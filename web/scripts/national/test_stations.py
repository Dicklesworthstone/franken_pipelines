"""Tests of the compressor stations: how two federal lists become one, whose line each is on, and where a line is cut for one.

    python3 -B -m unittest test_stations        # from web/scripts/national. With NATIONAL_SOURCES set, also holds the shipped file to both lists
"""
import gzip
import json
import math
import os
import re
import unittest
from collections import Counter
from types import SimpleNamespace

import numpy as np

import build
import facts
import finer
import network
import stations
from network import albers

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national")
SOURCES = os.environ.get("NATIONAL_SOURCES")
MILE_OF_LATITUDE = 1 / 69.0


def older(name, company, miles=0.0, hp=None, owner=None):
    """A station of the older list, so many miles north of 40° N, 90° W."""
    return {"name": name, "key": company, "owner": company if owner is None else owner, "operator": company, "at": (-90.0, 40 + miles * MILE_OF_LATITUDE), "hp": hp, "units": None}


def newer(name, owners, miles=0.0, hp=None):
    lines = stations.owned(owners)
    line = stations.named(name, lines)
    return {"name": name, "owners": owners, "at": (-90.0, 40 + miles * MILE_OF_LATITUDE), "hp": hp, "units": None, "line": line, "lines": [line] if line else lines}


class Pairing(unittest.TestCase):
    def test_one_station_with_two_names_and_two_places_is_one(self):
        old = [older("ANOTHER", "TENNESSEE", 1), older("#871 - CAMPBELLSVILLE", "TENNESSEE", 13), older("HERSCHER", "AMERICA", 0.2)]
        # By its number, 13 miles off, though another of the company's is nearer. The second has no word in common, but nothing else is that near.
        new = [newer("TGP Station 871 Campbellsville, KY", "KINDER MORGAN INC (100%)"), newer("NGPL Station 201", "KINDER MORGAN INC (100%)")]
        self.assertEqual(stations.paired(new, old), {0: 1, 1: 2})
        # The two lists have some 35 miles apart. A creek in both names doesn't make two stations one.
        old = [older("ELBERTA", "KERN RIVER", 34.8, 31000), older("ROCK CREEK COMPRESSOR STATION", "KERN RIVER", 20)]
        new = [newer("KERN RIVER GAS TRANSMISSION COMPANY: ELBERTA", "BERKSHIRE HATHAWAY INC (100%)", 0, 31000), newer("KERN RIVER GAS TRANSMISSION COMPANY: SALT CREEK", "BERKSHIRE HATHAWAY INC (100%)")]
        self.assertEqual(stations.paired(new, old), {0: 0})

    def test_a_station_that_the_older_list_has_twice_is_there_once(self):
        rows = [older("ROBERSON (GREEN RIVER BASIN)", "OVERTHRUST", 0, 30000), older("ROBERSON", "OVERTHRUST", 0.13, 30000), older("ROBERSON", "RUBY", 0.13, 30000), older("ROBERSON", "OVERTHRUST", 4, 30000)]
        self.assertEqual(stations.once(rows), [rows[0], rows[2], rows[3]])
        # Stations with numbers of their own, or other power, or none given, aren't known to be one.
        rows = [older("FIDLAR 2", "MOUNTAINWEST", 0, 8070), older("FIDLAR 4", "MOUNTAINWEST", 0, 8070), older("OAKFORD", "TEXAS EASTERN", 0, 43800), older("OAKFORD", "TEXAS EASTERN", 0, 24200), older("HOBSON", "REDCLIFF"), older("HOBSON", "REDCLIFF")]
        self.assertEqual(stations.once(rows), rows)

    def test_two_companies_stations_in_one_town_both_stay(self):
        old = [older("GILLIS", "TEXAS EASTERN", 0.1, 15600), older("WAHA", "EL PASO", 0.3, 14640)]
        new = [newer("Gillis Compressor Station", "CHENIERE ENERGY INC (100%)", 0, 55782), newer("GCX Waha Compressor Station, TX", "KINDER MORGAN INC (34%); TARGA GCX PIPELINE LLC (25%)", 0.3, 20000)]
        # Kinder Morgan runs El Paso's lines too, but this station's name says that it is on Gulf Coast Express.
        self.assertEqual(stations.paired(new, old), {})

    def test_a_station_that_changed_hands_is_known_by_its_power(self):
        old = [older("DELHI", "GULF SOUTH", 0, 45000)]
        self.assertEqual(stations.paired([newer("Delhi Compressor Station", "AN OWNER NOBODY KNOWS (100%)", 0.1, 44400)], old), {0: 0})
        self.assertEqual(stations.paired([newer("Delhi Compressor Station", "AN OWNER NOBODY KNOWS (100%)", 0.1, 4740)], old), {})
        self.assertEqual(stations.paired([newer("Delhi Compressor Station", "AN OWNER NOBODY KNOWS (100%)", 2, 44400)], old), {})

    def test_no_station_is_paired_twice_and_its_own_companys_comes_first(self):
        old = [older("DELHI", "SOUTHEAST SUPPLY HEADER", 0, 45000)]
        new = [newer("COLUMBIA GULF TRANSMISSION CO - DELHI COMPRESSOR STATION", "TRANSCANADA PIPELINE USA LTD (100%)", 0, 47128), newer("Delhi (SESH) Compressor Station", "ENBRIDGE (US) INC (50%); ENERGY TRANSFER LP (50%)", 0.04, 44400)]
        self.assertEqual(stations.paired(new, old), {1: 0})


class Names(unittest.TestCase):
    def test_a_name_says_which_of_its_owners_lines_it_is_on(self):
        kinder, tc = stations.owned("KINDER MORGAN INC (100%)"), stations.owned("GIP Pilot Acquisition Partners LP (40%); TRANSCANADA PIPELINE USA LTD (60%)")
        for name, lines, line in (
            ("GCX Rankin Compressor Station, TX", kinder, "GULF COAST EXPRESS"), ("SNG Station 5211 Gwinville, MS", kinder, "SOUTHERN"), ("Lamar Compressor Station", kinder, ""),
            ("Columbia Gulf Transmission - Cane Ridge CS", tc, "COLUMBIA GULF"), ("Columbia Gas Transmission - Mount Olive", tc, "COLUMBIA"),
            ("Southern Star -Hugoton Compressor Station", ["SOUTHERN STAR CENTRAL"], "SOUTHERN STAR CENTRAL"), ("TRANSCO STATION 610", stations.owned("THE WILLIAMS COS INC (100%)"), "TRANSCONTINENTAL"),
        ):
            self.assertEqual(stations.named(name, lines), line, name)
        # Cut short, a name that two of the owner's lines begin with says nothing.
        self.assertEqual(stations.named("Kinder Morgan Station 5", ["KINDER MORGAN TEXAS", "KINDER MORGAN LOUISIANA"]), "")

    def test_a_station_is_called_what_tells_it_from_the_others(self):
        for name, line, said in (
            ("GCX Devils River Compressor Station, TX", "GULF COAST EXPRESS", "Devils River"), ("KERN RIVER GAS TRANSMISSION COMPANY: VEYO COMPRESSOR STATION", "KERN RIVER", "Veyo"),
            ("Eastern Gas Transmission and Storage - Mullet Station (Tran)", "EASTERN STORAGE", "Mullet"), ("NORTHWEST PIPELINE GP - MUDDY CREEK C/S", "NORTHWEST PIPELINE", "Muddy Creek"),
            ("TRANSCO STATION 042", "TRANSCONTINENTAL", "Station 42"), ("Rover - Mainline CS #2", "ROVER", "Mainline Station 2"), ("MCKNIGHT CMP STN", "", "McKnight"), ("WTG HUGOTON, LP", "", "WTG Hugoton"),
            ("Red Bluff Express Compressor Station", "RED BLUFF EXPRESS", "Red Bluff Express"), ("PHP 285 Compressor Station", "PERMIAN HIGHWAY", "285"), ("SILSBEE Compressor Station", "", "Silsbee"),
            ("Station 8 - CORONA", "", "Station 8 - Corona"), ("APT Howard Compressor Station", "", "APT Howard"),
        ):
            self.assertEqual(stations.said(name, line), said)

    def test_an_owner_goes_by_its_own_name(self):
        self.assertEqual(stations.goes_by("TRANSCANADA PIPELINE USA LTD (100%)"), "TC Energy")
        self.assertEqual(stations.goes_by("KINDER MORGAN INC (50%); REGENCY ENERGY PARTNERS LP (50%)"), "KINDER MORGAN INC")


class Standing(unittest.TestCase):
    """One company's 70-mile line and another's, with stations put on them."""

    def network(self):
        lines = [[(-100.0, 40.0), (-99.5, 40.0), (-99.0, 40.0)], [(-100.0, 40.02), (-99.0, 40.02)]]
        nodes = [(*p, "end") for line in lines for p in (line[0], line[-1])]
        links = [(0, 0, 1, lines[0]), (1, 2, 3, lines[1])]
        miles = np.array([network.length(p) for p in lines])
        return SimpleNamespace(
            nodes=nodes, links=links, state=np.array(["KS"] * 4), states=SimpleNamespace(of=lambda at: np.array(["NE"] * len(at))), group=np.arange(4), count=4, group_state=np.array(["KS"] * 4), put=np.array([5.0, -5.0, 1.0, -1.0]),
            months=[np.array([5.0, -5.0, 1.0, -1.0])] * 12, miles=miles, inches=np.array([42, 12]), strands=np.array([1, 2]), mix=np.array([[0, 0, 0, 0], [12, 8, 0, 0]]), known=np.array([2, 0]), operator=np.array(["A", "B"]), k=miles * 3, q=np.array([5.0, 1.0]),
            a=np.array([0, 2]), b=np.array([1, 3]), a_state=np.array(["KS"] * 2), b_state=np.array(["KS"] * 2))

    def station(self, share, line="A", off=0.0, reach=stations.ON_LINE, **more):
        return {"at": (-100.0 + share, 40.0 + off * MILE_OF_LATITUDE), "lines": [line], "reach": reach, "from": "", **more}

    def test_a_line_is_cut_where_a_station_stands_and_nothing_else_changes(self):
        n = self.network()
        miles, k = n.miles.copy(), n.k.copy()
        spots, parent = build.stood(n, [self.station(0.25)])
        self.assertEqual(parent, [0])
        metres, link, node = spots[0]
        self.assertLess(metres, 40)  # a parallel bends on the map, and the line is straight between its corners
        self.assertAlmostEqual(n.nodes[node][0], -99.75, places=4)
        self.assertIn(node, n.links[link][1:3])
        mine = [0, 2]
        self.assertAlmostEqual(n.miles[mine].sum(), miles[0])
        self.assertAlmostEqual(n.k[mine].sum(), k[0])
        self.assertAlmostEqual(min(n.miles[mine]) / miles[0], 0.25, places=3)
        self.assertEqual((n.inches[mine].tolist(), n.known[mine].tolist(), n.q[mine].tolist(), n.operator[mine].tolist()), ([42, 42], [2, 2], [5.0, 5.0], ["A", "A"]))
        # The other line is as it was, nothing enters at the new place in any month, and the two pieces meet there.
        self.assertEqual((n.miles[1], n.k[1], n.inches[1], n.strands[1]), (miles[1], k[1], 12, 2))
        self.assertEqual((n.count, n.put[4], [m[4] for m in n.months]), (5, 0.0, [0.0] * 12))
        self.assertEqual(Counter([*n.a, *n.b])[4], 2)
        self.assertEqual((n.state[4], n.group_state[4]), ("NE", "NE"))

    def test_stations_by_an_end_or_by_each_other_make_no_short_pieces(self):
        n = self.network()
        spots, parent = build.stood(n, [self.station(0.005), self.station(0.5), self.station(0.505), self.station(0.997)])
        self.assertEqual(len(parent), 1)
        self.assertEqual((spots[0][2], spots[3][2]), (0, 1))
        self.assertEqual(spots[1][2], spots[2][2])
        # The line is in two now, and each station is on the piece that its place is an end of.
        for _, link, node in spots.values():
            self.assertIn(node, n.links[link][1:3])
        self.assertEqual({spots[0][1], spots[3][1]}, {0, 2})
        self.assertGreater(n.miles.min(), 1)

    def test_a_station_just_past_the_cut_for_another_is_on_the_piece_it_stands_by(self):
        n = self.network()
        rows = [self.station(0.25), self.station(0.255), self.station(0.5), self.station(0.505)]
        spots, parent = build.stood(n, rows)
        self.assertEqual((len(parent), spots[0][2] == spots[1][2], spots[2][2] == spots[3][2]), (2, True, True))
        for i, (_, link, _) in spots.items():
            self.assertLess(build.away(n, link, rows[i]["at"]), 40)

    def test_a_station_within_two_miles_of_a_joint_stands_at_it(self):
        def network_of(*ends):
            nodes = [(-100.0, 40.0, "end"), *((*p, "end") for p in ends)]
            links = [(i, 0, i + 1, [(-100.0, 40.0), p]) for i, p in enumerate(ends)]
            many, places = len(ends), len(nodes)
            miles = np.array([network.length(l[3]) for l in links])
            return SimpleNamespace(
                nodes=nodes, links=links, state=np.array(["KS"] * places), states=SimpleNamespace(of=lambda at: np.array(["KS"] * len(at))), group=np.arange(places), count=places, group_state=np.array(["KS"] * places),
                put=np.zeros(places), months=[], miles=miles, inches=np.full(many, 30), strands=np.ones(many, int), mix=np.zeros((many, 4)), known=np.ones(many, int), operator=np.array(["A"] * many), k=miles * 3, q=np.ones(many),
                a=np.zeros(many, int), b=np.arange(1, places), a_state=np.array(["KS"] * many), b_state=np.array(["KS"] * many))

        near, further = 0.03, 0.05  # degrees along the first line, 1.6 and 2.7 miles
        three = (-99.0, 40.0), (-101.0, 40.0), (-100.0, 39.0)
        spots, parent = build.stood(network_of(*three), [self.station(near)])
        self.assertEqual((parent, spots[0][2]), ([], 0))
        spots, parent = build.stood(network_of(*three), [self.station(further)])
        self.assertEqual((parent, spots[0][2]), ([0], 4))
        # As near an end where nothing else meets, or where only one line goes on as another, it has a place of its own.
        spots, parent = build.stood(network_of(*three), [self.station(1 - near)])
        self.assertEqual((parent, spots[0][2]), ([0], 4))
        spots, parent = build.stood(network_of(*three[:2]), [self.station(near)])
        self.assertEqual((parent, spots[0][2]), ([0], 3))

    def test_a_station_is_only_put_on_its_own_companys_line_and_not_from_too_far(self):
        n = self.network()
        # Half a mile from A's line and a mile from B's, whose it is. Then one 10 miles off, by its owner and by its name, and one of nobody's.
        rows = [self.station(0.25, "B", 0.4), self.station(0.5, "A", -10), self.station(0.6, "A", -10, stations.NAMED), self.station(0.7, "C")]
        spots, _ = build.stood(n, rows)
        self.assertEqual(sorted(spots), [0, 2])
        self.assertEqual((n.operator[spots[0][1]], n.operator[spots[2][1]]), ("B", "A"))
        # EPA's stations reach further when their owner has only one line about, and not when it could be on two.
        spots, _ = build.stood(self.network(), [{**self.station(0.5, "A", -10), "from": stations.EPA}, {**self.station(0.6, "A", -10), "lines": ["A", "B"], "from": stations.EPA}])
        self.assertEqual(sorted(spots), [0])

    def test_a_strong_station_is_on_the_line_that_can_use_it(self):
        def size(branch, off=0.1, **more):
            """Of the line that a station is put on, beside a 42-inch branch that carries this much and a 12-inch line with 200 a mile north of it."""
            n = self.network()
            n.operator, n.q = np.array(["A", "A"]), np.array([branch, 200.0])
            spots, _ = build.stood(n, [self.station(0.5, "A", off, stations.OWNED, **more)])
            return n.inches[spots[0][1]]

        self.assertEqual(size(1.0), 42)  # with no power known it is on the nearest
        self.assertEqual(size(1.0, hp=100), 42)  # as it is where the branch can use what it has
        self.assertEqual(size(1.0, hp=20_000), 12)
        self.assertEqual(size(1.0, -3, hp=20_000), 12)
        self.assertEqual(size(1.0, -4, hp=20_000), 42)  # the other is out of reach
        for carries in (150.0, -150.0):  # a line that can use most of it, much nearer, is still the likelier, whichever way its gas goes
            self.assertEqual(size(carries, hp=20_000), 42)

    def test_its_second_record_is_used_when_the_first_puts_it_nowhere(self):
        row = self.station(0.25, "C", **{"or": {"at": (-99.5, 40.0), "lines": ["A"], "reach": stations.OWNED, "line": "A"}})
        spots, _ = build.stood(self.network(), [row])
        self.assertEqual((sorted(spots), row["at"], row["line"]), ([0], (-99.5, 40.0), "A"))
        # So it is when the first is in reach of the line but further from it, unless it is as near as the older list mostly is.
        for off, at in ((-3, -99.5), (-1, -99.75)):
            row = self.station(0.25, "A", off, **{"or": {"at": (-99.5, 40.0), "lines": ["A"], "reach": stations.OWNED, "line": "A"}})
            spots, _ = build.stood(self.network(), [row])
            self.assertEqual((sorted(spots), row["at"][0]), ([0], at))

    def test_a_place_by_the_mile(self):
        line = [(-100.0, 40.0), (-99.5, 40.0), (-99.5, 39.5)]
        first = network.miles(*line[:2])
        x, y = stations.along(line, first + 10)
        self.assertAlmostEqual(x, -99.5)
        self.assertAlmostEqual((40.0 - y) * 69, 10, delta=0.1)
        with self.assertRaises(ValueError):
            stations.along(line, 100)


class Shipped(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with open(f"{DATA}/facts.json") as f:
            cls.facts = json.load(f)
        cls.rows = cls.facts["stations"]
        cls.head, cls.lines = finer.unpack(f"{DATA}/lines.bin.gz")[:2]
        cls.company = [c["name"] for c in cls.facts["companies"]]

    def on(self, name):
        return [s for s in self.rows if "link" in s and self.company[self.lines["company"][s["link"]]] == name]

    def test_the_lines_built_since_2018_have_their_own_stations(self):
        names = lambda line, by: sorted(s["name"] for s in self.on(line) if s.get("from") == by and s["company"] == line)
        self.assertEqual(names("Gulf Coast Express", "EPA"), ["Big Wells", "Devils River", "Rankin", "Waha"])
        self.assertEqual(names("Permian Highway Pipeline", "EPA"), ["285", "Big Lake", "Coyanosa", "Junction", "Lockhart", "Praha"])
        self.assertEqual(names("Rover Pipeline", "EPA"), ["Mainline Station 1", "Mainline Station 2", "Mainline Station 3"])
        self.assertGreaterEqual(len(self.on("Whistler Pipeline")), 6)
        # In order from the north, by the horsepower of the permit, which gives the three 171,600 in all.
        permit = sorted((-s["y"], s["name"], s["hp"], s["from"]) for s in self.on("Mountain Valley Pipeline"))
        self.assertEqual([row[1:] for row in permit], [("Bradshaw", 89600, "FERC"), ("Harris", 41000, "FERC"), ("Stallworth", 41000, "FERC")][:: 1 if permit[0][1] == "Bradshaw" else -1])

    def test_each_station_on_a_line_has_its_place_in_the_solver_with_its_power(self):
        head, a = finer.unpack(f"{DATA}/flow.bin.gz")[:2]
        power, alone = Counter(), 0
        for s in self.rows:
            self.assertEqual("place" in s, "link" in s, s["name"])
            if "place" in s:
                power[s["place"]] += s.get("hp", 0)
                r = a["run"][s["link"]] - 1
                if r < 0:
                    alone += 1  # both ends of its line are one place to the solver
                else:
                    self.assertIn(s["place"], (a["a"][r], a["b"][r]), s["name"])
        self.assertLess(alone, 5)
        self.assertEqual({p: hp + 1 for p, hp in power.items()}, {int(p): int(a["pumping"][p]) for p in np.flatnonzero(a["pumping"])})

    def test_a_line_that_was_cut_keeps_its_name(self):
        head, lines = finer.alone(self.head, self.lines)
        cut, called = head["cut"], finer.names(DATA)
        with gzip.open(f"{DATA}/listed.json.gz") as f:
            said = json.load(f)
        # Lines that carry no gas now are on the drawing and not here.
        count = head["gas"] - len(cut)
        self.assertGreater(count, 0.99 * said["gas"]["links"])
        self.assertLess(count, said["gas"]["links"])
        for i, whole in enumerate(cut):
            i += count
            self.assertEqual(called.get(i), called.get(whole))
            self.assertEqual([lines[c][i] for c in ("company", "inches", "known", "feature")], [lines[c][whole] for c in ("company", "inches", "known", "feature")])
        # The other products come after the gas, and their names with them.
        first = head["gas"]
        for layer in network.LAYERS[1:]:
            self.assertEqual({i: n for i, n in called.items() if first <= i < first + said[layer]["links"]}, {first + i: n for i, n in said[layer]["called"]})
            first += said[layer]["links"]
        self.assertEqual(first, head["links"])
        # A name stays with its own line, though others before it on the drawing are gone.
        named = {i: n for i, n in called.items() if i < head["gas"]}
        self.assertGreaterEqual(len(named), len(said["gas"]["called"]))
        self.assertEqual([(n, self.company[self.lines["company"][i]]) for i, n in named.items() if not self.company[self.lines["company"][i]].startswith(n)], [])

    @unittest.skipUnless(SOURCES, "NATIONAL_SOURCES is not set")
    def test_every_station_of_both_lists_is_there_once_and_no_address_is(self):
        old, new = stations.once(facts.stations(SOURCES)), stations.epa(SOURCES)
        self.assertLess(len(old), len(facts.stations(SOURCES)))
        pairs = stations.paired(new, old)
        self.assertGreater(len(new), 640)
        self.assertGreater(len(pairs), 460)
        permitted = sum(len(rows) for rows in stations.PERMITTED.values())
        # Canada's come last, from a register of its own.
        rows = [s for s in self.rows if s.get("from") != "NPRI"]
        self.assertEqual(rows, self.rows[: len(rows)])
        self.assertEqual(len(rows), len(old) + len(new) - len(pairs) + permitted)
        xy = lambda s: tuple(round(v / build.UNIT) for v in albers(*s["at"]))
        there = Counter((s["x"], s["y"], s.get("hp")) for s in rows[len(old) : len(rows) - permitted])
        self.assertEqual(there, Counter((*xy(s), round(s["hp"]) if s["hp"] else None) for i, s in enumerate(new) if i not in pairs))
        for i, n in pairs.items():
            if new[i]["hp"]:
                self.assertEqual((self.rows[n]["hp"], self.rows[n]["from"]), (round(new[i]["hp"]), "both"))
        # No station of EPA's alone stands within half a mile of one of the same company's that isn't on both lists.
        rest = [(albers(*s["at"]), {s["key"], s["owner"]}) for n, s in enumerate(old) if n not in pairs.values()]
        for i, s in enumerate(new):
            if i not in pairs:
                self.assertEqual([o for at, o in rest if math.dist(at, albers(*s["at"])) < stations.CLOSE and o & set(s["lines"])], [], s["name"])
        text = json.dumps(self.facts, ensure_ascii=False).upper()
        with open(f"{SOURCES}/epa-ghgrp/transmission-compression-{stations.YEAR}.json") as f:
            written = {r[k].strip().upper() for r in json.load(f) for k in ("address1", "address2") if r[k]}
        written = {w for w in written if re.search(r"\d", w) and len(w) > 7}
        self.assertGreater(len(written), 400)
        self.assertEqual([w for w in written if w in text], [])
        self.assertEqual({k for s in self.rows for k in s}, {"name", "company", "x", "y", "hp", "units", "from", "link", "metres", "place"})


if __name__ == "__main__":
    unittest.main()
