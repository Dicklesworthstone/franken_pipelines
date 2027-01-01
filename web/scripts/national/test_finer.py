"""The close map of Texas and federal waters. With NATIONAL_SOURCES set, the shipped files are also held to the two lists they are from."""
import glob
import gzip
import json
import os
import re
import tempfile
import unittest
from collections import defaultdict
from functools import cache

import numpy as np

import finer
import laid
from fit import unpack

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = f"{HERE}/../../data/national"
SOURCES = os.environ.get("NATIONAL_SOURCES")


@cache
def about():
    with open(f"{DATA}/finer/about.json") as f:
        return json.load(f)


@cache
def shipped():
    """Every square: {(x, y): (rows, arrays, corners in metres, where each line's corners end)}."""
    out = {}
    for x, y in about()["tiles"]:
        head, a = unpack(f"{DATA}/finer/{x}.{y}.bin.gz")[:2]
        out[x, y] = head["rows"], a, np.column_stack([a["x"], a["y"]]) * float(head["unit"]), np.cumsum(a["count"].astype(np.int64))
    return out


def lengths(points, ends):
    """Miles of each line."""
    steps = np.hypot(*np.diff(points, axis=0).T)
    steps[ends[:-1] - 1] = 0
    along = np.concatenate([[0], np.cumsum(steps)])
    return (along[ends - 1] - along[np.concatenate([[0], ends[:-1]])]) / finer.MILE


def texas(**more):
    return {"OPERATOR": "PLAINS PIPELINE, L.P.", "SYSTEM_NAME": "CACTUS II PIPELINE", "COMMODITY": "CRUDE OIL", "SYSTEM_TYPE": "Crude Transmission", "STATUS": "In Service", "DIAMETER": 26, **more}


def sea(**more):
    return {"STATUS_CODE": "ACT", "PROD_CODE": "GAS", "PPL_SIZE_CODE": "12", "SDE_COMPANY_DESG": "HIGH ISLAND OFFSHORE SYSTEM LL", **more}


class OneRecord(unittest.TestCase):
    def test_a_line_keeps_what_the_state_says_of_it(self):
        gas, crude = finer.PRODUCTS.index("gas"), finer.PRODUCTS.index("crude")
        self.assertEqual(finer.texan(texas()), ("Plains Pipeline", "Cactus II", crude, finer.KINDS.index("transmission"), 26, 26))
        self.assertEqual(finer.texan(texas(COMMODITY="NATURAL GAS", SYSTEM_TYPE="Gas Gathering", DIAMETER=4.5)), ("Plains Pipeline", "", gas, finer.KINDS.index("gathering"), 4.5, 4.5))
        self.assertEqual(finer.PRODUCTS[finer.texan(texas(COMMODITY="CARBON DIOXIDE"))[2]], "carbon dioxide")

    def test_a_line_keeps_what_the_federal_list_says_of_it(self):
        self.assertEqual(finer.offshore(sea()), ("High Island Offshore System", "", finer.PRODUCTS.index("gas"), finer.KINDS.index("offshore"), 12.75, 12.75))
        self.assertEqual(finer.offshore(sea(PPL_SIZE_CODE="06-010"))[4:], (6.63, 10.75))
        self.assertEqual([finer.across(c) for c in ("06", "010", "24", "4.5", "13")], [6.63, 10.75, 24, 4.5, 13])
        # One pipe has one size, whichever way BSEE writes it.
        for code, full in (("01", 1.32), ("02", "02 3/8"), ("03", "03 1/2"), ("04", "04 1/2"), ("05", 5.56), ("06", "06 5/8"), ("07", "07 5/8"), ("08", "08 5/8"),
                           ("09", "09 5/8"), ("10", "10 3/4"), ("11", "11 3/4"), ("12", "12 3/4")):
            self.assertEqual(finer.across(code), finer.across(full) if isinstance(full, str) else full, code)
            self.assertEqual(laid.nominal(finer.across(code)), int(code), code)

    def test_a_line_that_isnt_open_yet_says_when_it_will_be(self):
        eiger = texas(OPERATOR="WWM OPERATING, LLC", SYSTEM_NAME="EIGER EXPRESS PIPELINE", COMMODITY="NATURAL GAS", SYSTEM_TYPE="Gas Transmission", DIAMETER=48, T4PERMIT="10730")
        said = finer.texan(eiger)
        self.assertEqual(said, ("WWM Operating", "Eiger Express", finer.PRODUCTS.index("gas"), finer.KINDS.index("coming"), 48, 48, "mid-2028"))
        self.assertFalse(finer.is_open(said))
        # Bay Runner is listed as a part of Whistler, which has been open since 2021 under a permit of its own.
        whistler = {**eiger, "SYSTEM_NAME": "WHISTLER PIPELINE"}
        self.assertEqual(finer.texan({**whistler, "T4PERMIT": "10648"})[1], "Bay Runner")
        self.assertEqual(finer.texan({**whistler, "T4PERMIT": "10074"})[1::2], ("Whistler", finer.KINDS.index("transmission"), 48))

    def test_what_is_out_of_use_or_isnt_a_pipeline_is_left_out(self):
        self.assertEqual(finer.texan(texas(STATUS="Abandoned")), "not in service")
        self.assertEqual(finer.texan(texas(COMMODITY="FULL WELL STREAM WATER")), "carries no oil or gas")
        for status in ("ABN", "REM", "OUT", "PABN", "PROP", "CNCL"):
            self.assertEqual(finer.offshore(sea(STATUS_CODE=status)), "not in service", status)
        for code in ("CBLP", "CBLC", "UMB", "UMBH", "CSNG", "H2O", "CHEM", "AIR", "SERV", "TEST", None):
            self.assertEqual(finer.offshore(sea(PROD_CODE=code)), "carries no oil or gas", code)

    def test_a_system_is_named_only_if_it_is_a_known_pipeline(self):
        for name in ("SAMSON LONE STAR LP ROLAND ANDERSON GAS*", "KUENEMANN", "D17-4-4", "", None):
            self.assertEqual(finer.texan(texas(SYSTEM_NAME=name))[1], "", name)

    def test_operators_are_called_what_people_call_them(self):
        for listed, said in {
            "ENTERPRISE PRODUCTS OPERATINGLLC": "Enterprise Products Operating",
            "ENBRIDGE OFFSHORE (GAS GATHERI": "Enbridge Offshore (Gas Gathering)",
            "DAUPHIN ISLAND GATHERING PARTN": "Dauphin Island Gathering Partners",
            "BP EXPLORATION & PRODUCTION IN": "BP Exploration & Production",
            "KINDER MORGAN CO2 COMPANY, L.P.": "Kinder Morgan CO2",
            "LLOG EXPLORATION OFFSHORE LLC": "LLOG Exploration Offshore",
            "BRAZOS MIDSTREAM OPRTNG III, LLC": "Brazos Midstream Operating III",
            "ENBRIDGE OFFSHORE FACILITIES, ": "Enbridge Offshore Facilities",
        }.items():
            self.assertEqual(finer.called(listed), said)

    def test_a_person_isnt_named_but_a_company_called_after_one_is(self):
        for person in ("DOE, JANE Q.", "ROE, R.J.", "JANE Q. DOE", "J Q PUBLIC", "", None):
            self.assertEqual(finer.called(person), "", person)
        self.assertEqual(finer.called("DOE, JANE Q. COMPANY, L.P."), "Jane Q. Doe Co")
        self.assertEqual(finer.called("DOE, JANE INC"), "Jane Doe Inc")
        self.assertEqual(finer.called("DOE, JANE NATURAL GAS CORP"), "Jane Doe Natural Gas Corp")
        # Without its last word this would read as a person's name.
        self.assertEqual(finer.called("JANE Q. PUBLIC, LLC"), "Jane Q. Public LLC")
        self.assertEqual(finer.called("J Q PUBLIC, INC."), "J Q Public Inc")


class Joining(unittest.TestCase):
    def line(self, *points):
        return np.array(points, float)

    def test_pieces_are_joined_end_to_end_and_never_through_a_junction(self):
        a, b, c = self.line((0, 0), (10, 0)), self.line((20, 5), (10, 0)), self.line((20, 5), (30, 5))
        whole, = finer.joined([a, b, c])
        self.assertEqual(sorted(whole[:, 0].tolist()), [0, 10, 20, 30])
        self.assertAlmostEqual(finer.miles(whole), sum(map(finer.miles, (a, b, c))))
        self.assertEqual(len(finer.joined([a, b, self.line((10, 0), (10, 50))])), 3)

    def test_a_line_listed_twice_is_drawn_once(self):
        a = self.line((0, 0), (4000, 0))
        self.assertEqual(len(finer.joined([a, a[::-1].copy()])), 1)


class Sampling(unittest.TestCase):
    def test_a_line_has_the_same_samples_whatever_lines_come_before_it(self):
        rng = np.random.default_rng(4)
        line = np.cumsum(rng.uniform(-300, 700, (12, 2)), axis=0)
        alone = finer.sampled([line], 200)
        self.assertTrue(len(alone[0]) > 10)
        for before in ([], [np.array([[0, 0], [x, 0]], float) for x in rng.uniform(1, 900, 30)]):
            points, way, on, along = finer.sampled([*before, line], 200)
            mine = on == len(before)
            for got, want in ((points, alone[0]), (way, alone[1]), (along, alone[3])):
                np.testing.assert_allclose(got[mine], want, atol=1e-6)

    def test_samples_are_a_step_apart_from_half_a_step_in(self):
        lines = [np.array([[0, 0], [x, 0]], float) for x in (99, 101, 299, 301, 1000)]
        points, _, on, along = finer.sampled(lines, 200)
        self.assertEqual(np.bincount(on, minlength=5).tolist(), [0, 1, 1, 2, 5])
        np.testing.assert_allclose(along[on == 4], [100, 300, 500, 700, 900])
        np.testing.assert_allclose(points[on == 4][:, 0], [100, 300, 500, 700, 900])


class OnePipeDrawnTwice(unittest.TestCase):
    """Acme's line on the national map is 40 km long, and what the state lists beside it differs from test to test."""

    ours = np.array([[0, 0], [40_000, 0]], float)

    def twins(self, listed, operator, company="Acme Pipeline"):
        # A second company's line keeps the first from being the only one there is to match.
        other = np.array([[0, 90_000], [40_000, 90_000]], float)
        return finer.Twins([self.ours, other], [7, 8], [company, "Other Gas"], [True, True], [np.array(listed, float)], [operator])

    def test_the_companys_own_line_beside_it_is_the_same_pipe(self):
        t = self.twins([[0, 400], [40_000, 900]], "Acme Operating")
        self.assertEqual((t.hidden, t.rest), ([7], []))
        self.assertEqual([link for link, _ in t.parts(0)], [7])

    def test_so_is_that_of_whoever_has_bought_it(self):
        self.assertEqual(self.twins([[0, 400], [40_000, 900]], "Buyer Midstream").hidden, [7])

    def test_one_that_is_far_off_or_runs_across_it_is_another(self):
        for listed in ([[0, 3600], [40_000, 3600]], [[20_000, -20_000], [20_000, 20_000]]):
            t = self.twins(listed, "Acme Operating")
            self.assertEqual(t.hidden, [])
            self.assertEqual([link for link, _ in t.parts(0)], [-1])

    def test_a_strangers_line_that_runs_with_it_for_a_while_is_another(self):
        t = self.twins([[0, 400], [6000, 400]], "Stranger Oil")
        self.assertEqual(t.hidden, [])
        self.assertEqual([link for link, _ in t.parts(0)], [-1])

    def test_what_runs_on_past_the_list_is_carried_over(self):
        listed = [[0, 400], [30_000, 400], [30_500, 9000]]
        t = self.twins(listed, "Acme Operating")
        self.assertEqual(t.hidden, [7])
        (link, rest), = t.rest
        self.assertEqual(link, 7)
        self.assertLess(abs(rest[0][0] - 30_000), 2500)
        self.assertEqual(rest[-1].tolist(), [40_000, 0])
        (first, one), (second, two) = t.parts(0)
        self.assertEqual((first, second), (7, -1))
        self.assertLess(abs(one[-1][0] - 30_000), 600)
        self.assertAlmostEqual(finer.miles(one) + finer.miles(two), finer.miles(np.array(listed, float)))

    def test_a_line_far_away_changes_nothing_about_who_runs_a_listed_one(self):
        # A stranger's pipe lies beside a quarter of Acme's, give or take a sample. Whatever comes before it in the list, the answer is the same.
        for metres in (9_600, 9_800, 10_000, 10_200, 10_400):
            theirs = [np.array([[0, 400], [metres, 400]], float)]
            said = set()
            for far in range(0, 1_000, 200):
                away = np.array([[900_000, 0], [900_100 + far, 0]], float)
                t = finer.Twins([away, self.ours], [3, 7], ["Other Gas", "Acme Pipeline"], [True, True], theirs, ["Stranger Midstream"])
                said.add((bool(t.runs[0, list(t.names).index("Acme Pipeline")]), int(t.count.sum())))
            self.assertEqual(len(said), 1, (metres, said))

    def test_a_short_gap_in_the_list_is_no_reason_to_draw_the_sketch(self):
        t = finer.Twins([self.ours], [7], ["Acme Pipeline"], [True], [np.array(q, float) for q in ([[0, 400], [18_000, 400]], [[22_000, 400], [40_000, 400]])], ["Acme Operating"] * 2)
        self.assertEqual((t.hidden, t.rest), ([7], []))

    def named(self, called, systems, listed):
        """Acme's line and another of its own 3 km north, by what each is called, and listed lines by theirs."""
        shapes = [self.ours, self.ours + [0, 3000]]
        return finer.Twins(shapes, [7, 8], ["Acme Pipeline"] * 2, [True] * 2, [np.array(q, float) for q in listed], ["Acme Operating"] * len(listed), "gas", called, systems)

    def test_a_line_that_was_drawn_far_off_is_known_by_its_name(self):
        far = [[0, 12_000], [40_000, 12_000]]
        t = self.named(["Eagle", ""], ["Eagle"], [far])
        self.assertEqual((t.hidden, t.rest, [link for link, _ in t.parts(0)]), ([7], [], [7]))
        # Without the name, and with another's, it is a line of its own.
        for called, systems in ((["", ""], ["Eagle"]), (["Eagle", ""], [""]), (["Eagle", ""], ["Falcon"])):
            t = self.named(called, systems, [far])
            self.assertEqual((t.hidden, [link for link, _ in t.parts(0)]), ([], [-1]), (called, systems))

    def test_a_line_with_a_name_takes_nothing_from_the_one_it_runs_along(self):
        # Two pipes in one trench: the one called Eagle, which is also drawn, and an older one that has no name.
        t = self.named(["", "Eagle"], ["Eagle", ""], [[[0, 1300], [40_000, 1300]], [[0, 1200], [40_000, 1200]]])
        self.assertEqual([[link for link, _ in t.parts(i)] for i in (0, 1)], [[8], [7]])

    def test_a_branch_that_wasnt_drawn_stays_apart_from_the_line_it_leaves(self):
        t = self.named(["Eagle", ""], ["Eagle", "Eagle"], [[[0, 200], [40_000, 200]], [[20_000, 200], [20_000, 60_000]]])
        (near, _), (off, branch) = t.parts(1)
        self.assertEqual((near, off), (7, -1))
        self.assertGreater(finer.miles(branch), 34)

    def test_a_line_drawn_on_its_filed_route_isnt_the_lists_where_that_ends(self):
        # Eagle is filed for its first 40 km, to the state's edge. 20 km more of it run on in the next state, where somebody else mapped it.
        shapes, filed = [self.ours, np.array([[40_000, 0], [60_000, 0]], float)], [np.array([[0, 40], [40_000, 40]], float)]
        for added, hidden in (({"Eagle"}, [7]), ((), [7, 8])):
            t = finer.Twins(shapes, [7, 8], ["Acme Pipeline"] * 2, [True, False], filed, ["Acme Operating"], "gas", ["Eagle"] * 2, ["Eagle"], added)
            self.assertEqual((t.hidden, t.rest), (hidden, []), added)

    def test_a_link_too_short_to_see_goes_with_the_lines_it_joins(self):
        # 7 - two stubs - 10, and a stub that leaves 7 for a line that stays.
        shapes = [np.array(q, float) for q in ([[0, 0], [5000, 0]], [[5000, 0], [5060, 0]], [[5060, 0], [5060, 90]], [[5060, 90], [9000, 90]], [[0, 0], [0, 80]], [[0, 80], [0, 9000]])]
        links = [7, 8, 9, 10, 11, 12]
        self.assertEqual(finer.stubs(shapes, links, {7, 10}, []), {8, 9})
        self.assertEqual(finer.stubs(shapes, links, {7, 10, 12}, []), {8, 9, 11})
        self.assertEqual(finer.stubs(shapes, links, {7}, []), set())
        self.assertEqual(finer.stubs(shapes, links, set(), []), set())
        # Where a piece of 10 is carried over up to them, they are still what joins it.
        self.assertEqual(finer.stubs(shapes, links, {7, 10}, [np.array([[5060.0, 90], [8000, 90]])]), set())

    def test_names_are_alike_by_the_first_word_that_tells(self):
        for a, b in (("Kinder Morgan Texas Pipeline Co", "Kinder Morgan Tejas Pipeline"), ("ONEOK", "ONEOK NGL Pipeline"), ("NuStar Energy", "NuStar Logistics"), ("Northern Natural Gas Co", "Northern Natural Gas Co."), ("Texas Eastern Transmission Co", "Texas Eastern Transmission")):
            self.assertTrue(finer.alike(a, b), (a, b))
        for a, b in (("Texas Eastern Transmission Co", "Texas Pipeline"), ("Gulf South Pipeline Co", "Gulf Energy Storage Services"), ("El Paso Natural Gas Co", "El Toro Resources"), ("Northern Natural Gas Co", "Northern Border Pipeline")):
            self.assertFalse(finer.alike(a, b), (a, b))

    def test_a_known_sale_counts_where_the_buyer_has_only_a_part(self):
        listed = [np.array([[0, 400], [8000, 400]], float)]
        for product, hidden in (("crude", [7]), ("gas", [])):
            self.assertEqual(finer.Twins([self.ours], [7], ["Koch Pipeline Co"], [True], listed, ["Flint Hills Resources"], product).hidden, hidden, product)
        # One that `names.py` knows was sold whole counts as the buyer's from the start.
        self.assertEqual(finer.Twins([self.ours], [7], ["El Paso Texas Pipeline Co"], [True], listed, ["Enterprise Products Operating"], "gas").hidden, [7])


class Missing(unittest.TestCase):
    """A line that was drawn on two states' lists, and the river between them that neither has."""
    line = np.array([[0, 0], [10_000, 0], [20_000, 0]], float)
    west, east = np.array([[0, 30], [9000, 30]], float), np.array([[10_400, -20], [20_000, -20]], float)

    def test_the_piece_runs_from_the_end_of_one_to_the_start_of_the_other(self):
        (piece,) = finer.missing(self.line, [self.west, self.east])
        self.assertEqual((piece[0].tolist(), piece[-1].tolist()), ([9000, 30], [10_400, -20]))
        self.assertLess(finer.miles(piece) * finer.MILE, 1450)

    def test_where_there_is_no_other_it_runs_to_the_lines_own_end(self):
        (piece,) = finer.missing(self.line, [self.west])
        self.assertEqual((piece[0].tolist(), piece[-1].tolist()), ([9000, 30], [20_000, 0]))

    def test_nothing_is_missing_of_a_line_that_is_all_there_and_none_of_one_that_isnt_is_listed(self):
        self.assertEqual(finer.missing(self.line, [self.line + [0, 40]]), [])
        self.assertIsNone(finer.missing(self.line, [self.line + [0, 400]]))
        self.assertIsNone(finer.missing(self.line, []))


class Emptied(unittest.TestCase):
    def test_a_square_that_has_no_line_any_more_is_left_with_none(self):
        line, row = np.array([[0.0, 0.0], [400.0, 200.0]]), ("Somebody", "", 0, 0, 12.0, 12.0)
        with tempfile.TemporaryDirectory() as folder:
            for at in ("3.4", "-11.30"):
                finer.packed([(0, 7, line)], [row], [7], 2, f"{folder}/{at}.bin.gz")
            finer.emptied(folder, [[3, 4]], 2, {"license": "a license"})
            (kept, full), (gone, empty) = (unpack(f"{folder}/{at}.bin.gz")[:2] for at in ("3.4", "-11.30"))
        self.assertEqual((kept["lines"], len(full["x"]), full["hidden"].tolist()), (1, 2, [7]))
        self.assertEqual((gone["lines"], gone["rows"], gone["license"], {len(v) for v in empty.values()}), (0, [], "a license", {0}))


class TheFiles(unittest.TestCase):
    def test_every_square_holds_its_own_lines(self):
        self.assertEqual(sorted(f"{x}.{y}.bin.gz" for x, y in about()["tiles"]), sorted(f for f in os.listdir(f"{DATA}/finer") if f.endswith(".gz")))
        for (x, y), (rows, a, points, ends) in shipped().items():
            self.assertEqual(ends[-1], len(points))
            self.assertLess(a["row"].max(), len(rows))
            self.assertTrue((a["count"] >= 2).all())
            middles = (points[1:] + points[:-1])[np.setdiff1d(np.arange(len(points) - 1), ends[:-1] - 1)] / 2
            # A straight piece is in the square that its middle is in, give or take the rounding of its ends.
            self.assertTrue((np.abs(middles - (np.array([x, y]) + 0.5) * about()["side"]) <= about()["side"] / 2 + 2).all(), (x, y))

    def test_the_miles_are_those_of_the_lists(self):
        found, coming = defaultdict(float), defaultdict(float)
        for rows, a, points, ends in shipped().values():
            np.add.at(by := np.zeros(len(rows)), a["row"], lengths(points, ends))
            for row, v in zip(rows, by):
                if not finer.is_open(row):
                    coming[row[1]] += v
                elif finer.KINDS[row[3]] != "federal":
                    found[row[3] == finer.KINDS.index("offshore"), finer.PRODUCTS[row[2]]] += v
        for i, folder in enumerate(("texas-pipelines", "offshore-pipelines")):
            for product, t in about()["sources"][folder]["products"].items():
                listed = t["miles"] - t["repeated"]
                self.assertLess(abs(found.pop((bool(i), product)) - listed), 0.005 * listed, (folder, product))
        self.assertEqual(dict(found), {})
        # The lines that aren't open yet are all there, and in none of those miles.
        self.assertEqual(set(coming), {name for name, _ in finer.OPENS.values()})
        left = about()["sources"]["texas-pipelines"]["left"]["not open yet"]
        self.assertLess(abs(sum(coming.values()) - left), 0.005 * left)
        self.assertGreater(coming["Eiger Express"], 550)

    def test_no_line_that_isnt_open_stands_for_one_of_the_national_maps(self):
        for rows, a, *_ in shipped().values():
            self.assertFalse(a["link"][~np.array([finer.is_open(r) for r in rows])[a["row"]]].any())

    def test_no_line_has_a_telephone_number_a_code_or_a_person_for_a_name(self):
        names = {row[0] for rows, *_ in shipped().values() for row in rows if finer.KINDS[row[3]] != "federal"}
        self.assertGreater(len(names), 1000)
        for name in names:
            self.assertNotRegex(name, r"\d{3}\D?\d{4}|@|http")
            # A person is listed surname first, with a comma. No company here is but those with a part or a place after theirs.
            self.assertRegex(name.partition(",")[2], r"^$|Division|Inc\.-|Chemco")
            if not finer.BUSINESS.search(name.upper()):
                self.assertNotRegex(name, r"^[A-Z][a-z]*\.? [A-Z]\.? [A-Z][a-z]{2,}$")
        self.assertLessEqual({row[1] for rows, *_ in shipped().values() for row in rows}, {"", *finer.SYSTEMS.values(), *(name for name, _ in finer.OPENS.values())})

    def test_the_links_they_stand_in_for_are_the_national_maps(self):
        head = finer.alone(*unpack(f"{DATA}/lines.bin.gz")[:2])[0]
        given = set()
        for _, a, _, _ in shipped().values():
            self.assertLessEqual(a["link"].max(), head["links"])
            given.update(a["hidden"].tolist())
        self.assertLess(max(given), head["links"])
        self.assertGreater(len(given), 1000)


@unittest.skipUnless(SOURCES, "needs NATIONAL_SOURCES")
class AgainstTheLists(unittest.TestCase):
    def test_nothing_in_use_is_missing_and_no_line_is_more_than_four_metres_off(self):
        """Corners taken from all over both lists, each held to a line of its own operator, product, kind and size."""
        rng, spots = np.random.default_rng(1063), []
        for page in sorted(glob.glob(f"{SOURCES}/texas-pipelines/*.json.gz"))[7::60] + sorted(glob.glob(f"{SOURCES}/offshore-pipelines/*.json.gz"))[2::9]:
            with gzip.open(page) as f:
                features = json.load(f)["features"]
            reads, before = finer.texan if "texas" in page else finer.offshore, len(spots)
            for i in rng.permutation(len(features)):
                said, paths = reads(features[i]["attributes"]), (features[i].get("geometry") or {}).get("paths") or []
                if isinstance(said, tuple) and paths and len(spots) < before + 60:
                    corner = paths[0][rng.integers(len(paths[0]))]
                    spots.append((said, finer.albers(np.array(corner[:1]), np.array(corner[1:2]))[0]))
        self.assertGreater(len(spots), 500)
        off = []
        for said, spot in spots:
            best, (x, y) = np.inf, np.floor(spot / finer.SIDE).astype(int).tolist()
            # A straight piece is kept in the square that its middle is in, which may be the next one to its corner's.
            for square in ((x + i, y + j) for i in (-1, 0, 1) for j in (-1, 0, 1)):
                if square not in shipped():
                    continue
                rows, a, points, ends = shipped()[square]
                mine = np.isin(np.repeat(a["row"], a["count"]), [i for i, r in enumerate(rows) if tuple(r) == said])
                mine[ends - 1] = False
                s = np.flatnonzero(mine)
                if len(s):
                    p, d = points[s], points[s + 1] - points[s]
                    t = np.clip(((spot - p) * d).sum(1) / np.maximum((d * d).sum(1), 1e-9), 0, 1)
                    best = min(best, float(np.hypot(*(p + t[:, None] * d - spot).T).min()))
            off.append(best)
        worst = int(np.argmax(off))
        self.assertLess(off[worst], 4, spots[worst])

    def test_the_totals_are_those_of_the_lists(self):
        """Miles by product read straight from every page, and compared with what the build says it found."""
        pages = sorted(glob.glob(f"{SOURCES}/offshore-pipelines/*.json.gz"))
        miles, listed = defaultdict(float), 0
        for page in pages:
            with gzip.open(page) as f:
                for q in json.load(f)["features"]:
                    listed += 1
                    if q["attributes"]["STATUS_CODE"] == "ACT" and q["attributes"]["PROD_CODE"] in finer.PRODUCED:
                        for path in (q.get("geometry") or {}).get("paths") or []:
                            p = np.array(path)[:, :2]
                            miles[finer.PRODUCED[q["attributes"]["PROD_CODE"]]] += finer.miles(finer.albers(p[:, 0], p[:, 1]))
        self.assertGreater(listed, 17_000)
        for product, t in about()["sources"]["offshore-pipelines"]["products"].items():
            self.assertAlmostEqual(miles[product], t["miles"], delta=0.1)


if __name__ == "__main__":
    unittest.main()
