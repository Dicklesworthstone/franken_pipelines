"""Tests of the crude oil's ways: on small made-up networks, and on the files as they are shipped.

    python3 -m unittest test_crude                                    what is shipped, and the small networks
    NATIONAL_TWIN=... NATIONAL_SOURCES=... python3 -m unittest test_crude      EIA's own accounts too, and that nothing held out was used
"""
import builtins
import gzip
import json
import math
import os
import shutil
import tempfile
import unittest
from collections import defaultdict
from unittest import mock

import numpy as np

import crude
import fit
from crude import CANADA, US

TWIN, SOURCES = os.environ.get("NATIONAL_TWIN"), os.environ.get("NATIONAL_SOURCES")


def sent(count, arcs, put, heavy=0.0, **also):
    """The net flow of each kind in each line of a small network, and what found no way."""
    month = crude.Month()
    for (place, oil), v in put.items():
        month.add(place, oil, v, "wells")
    month.heavy = heavy
    every, us, canada, left = crude.moved(count, arcs, month, **also)
    out = defaultdict(lambda: np.zeros(2))
    for (*_, group, way), a, b in zip(every, us, canada):
        if group is not None:
            out[group] += np.array([a, b]) * way
    return {g: [round(float(x), 6) for x in v] for g, v in out.items()}, {(p, oil): round(v, 6) for p, oil, v in left}


def line(a, b, miles, most, group, both=True):
    return [(a, b, miles, most, group, 1)] + [(b, a, miles, most, group, -1)] * both


class Cheapest(unittest.TestCase):
    def test_oil_takes_the_short_way_until_it_is_busy_and_then_shares(self):
        two = line(0, 1, 100, 100, 0) + line(0, 1, 130, 100, 1)
        few, _ = sent(2, two, {(0, US): 20.0, (1, US): -20.0})
        self.assertEqual(few[0], [20, 0])
        self.assertEqual(few[1], [0, 0])
        many, left = sent(2, two, {(0, US): 150.0, (1, US): -150.0})
        self.assertFalse(left)
        self.assertAlmostEqual(many[0][US] + many[1][US], 150)
        self.assertGreater(many[0][US], many[1][US])
        self.assertLess(many[0][US], 100)  # the long way takes some before the short one is full

    def test_no_line_carries_more_than_it_can_and_the_rest_is_said(self):
        flow, left = sent(2, line(0, 1, 10, 100, 0), {(0, US): 150.0, (1, US): -150.0})
        self.assertEqual(flow[0], [100, 0])
        self.assertEqual(left, {(0, US): 50, (1, US): -50})
        # Both kinds have to fit in the same pipe, and oil can't pass itself the other way for nothing.
        flow, left = sent(2, line(0, 1, 10, 100, 0), {(0, US): 80.0, (1, US): -80.0, (0, CANADA): 80.0, (1, CANADA): -80.0})
        self.assertAlmostEqual(sum(flow[0]), 100)
        self.assertAlmostEqual(sum(v for v in left.values() if v > 0), 60)

    def test_a_line_that_runs_one_way_never_runs_the_other(self):
        flow, left = sent(2, line(0, 1, 10, 100, 0, both=False), {(1, US): 5.0, (0, US): -5.0})
        self.assertEqual(flow.get(0), [0, 0])
        self.assertEqual(left, {(1, US): 5, (0, US): -5})

    def test_a_refinery_built_for_one_kind_of_oil_does_not_take_the_other(self):
        flow, left = sent(2, line(0, 1, 10, 100, 0), {(0, CANADA): 30.0, (1, US): -30.0})
        self.assertEqual(flow[0], [0, 0])
        self.assertEqual(left, {(0, CANADA): 30, (1, US): -30})

    def test_canadas_heavy_oil_is_sold_on_the_gulf_and_only_there(self):
        # 0 is Alberta, 1 a hub on the way, 2 the Gulf, where a refinery wants 40. What is sold there is anyone's from there on.
        flow, left = sent(3, line(0, 1, 10, 100, 0) + line(1, 2, 10, 100, 1), {(0, CANADA): 40.0, (2, US): -40.0}, heavy=40.0, gulf=(2,))
        self.assertEqual((flow[0], flow[1], left), ([0, 40], [0, 40], {}))
        flow, left = sent(3, line(0, 1, 10, 100, 0) + line(1, 2, 10, 100, 1), {(0, CANADA): 40.0, (1, US): -40.0}, heavy=40.0, gulf=(2,))
        self.assertEqual(left, {})
        self.assertEqual(flow[1], [-40, 40])  # down to be sold, and the same again back up as anyone's

    def test_the_bakkens_own_lines_take_none_of_canadas(self):
        two = line(0, 1, 10, 100, 0) + line(0, 1, 50, 100, 1)
        flow, _ = sent(2, two, {(0, CANADA): 30.0, (1, CANADA): -30.0}, ours={0})
        self.assertEqual((flow[0], flow[1]), ([0, 0], [0, 30]))

    def test_a_ships_berth_takes_as_much_as_it_can_load(self):
        month = crude.Month()
        month.add(0, US, 90.0, "wells")
        month.add(3, US, -90.0, "sent")
        month.arcs = [(1, 3, 0.0, 30.0), (2, 3, 0.0, math.inf)]
        every, us, _, left = crude.moved(4, line(0, 1, 10, 100, 0) + line(0, 2, 500, 100, 1), month)
        by = {a[:2]: round(x, 6) for a, x in zip(every, us)}
        self.assertEqual((by[1, 3], by[2, 3], left), (30, 60, []))


class Counted(unittest.TestCase):
    def test_oil_that_passes_through_a_district_is_counted_from_where_it_came_to_where_it_went(self):
        v = np.ones(12)
        # A line from the Gulf through the Rockies to the Midwest, with 30 of its 100 left on the way; and another that only joins the first two.
        got = crude.between({(3, 4, 7): 100 * v, (4, 2, 7): 70 * v, (3, 4, 8): 5 * v, (3, 2, None): 9 * v})
        self.assertEqual({k: float(x[0]) for k, x in got.items() if x[0]}, {(3, 2): 70, (3, 4): 35})

    def test_the_oil_that_goes_out_and_back_in_the_same_line_is_not_counted(self):
        got = crude.between({(2, 4, 7): np.full(12, 10.0), (4, 2, 7): np.full(12, 10.0)})
        self.assertFalse(any(x.any() for x in got.values()))


class Shipped(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.head, cls.oil, _ = fit.unpack(f"{crude.DATA}/crude.bin.gz")
        cls.lines, cls.net, _ = fit.unpack(f"{crude.DATA}/lines.bin.gz")
        with open(f"{crude.DATA}/facts.json") as f:
            cls.facts = json.load(f)
        o, h = cls.oil, cls.head
        cls.flow, cls.canada = (o[k].reshape(13, h["parts"]).astype(float) for k in ("flow", "canada"))
        cls.hop, cls.put = o["hop_flow"].reshape(13, h["hops"]).astype(float), o["put_flow"].reshape(13, h["puts"]).astype(float)
        cls.web, cls.link = crude.Web(), o["link"].astype(int) + h["first"]  # the file counts the crude lines from their first

    def test_every_crude_line_has_its_oil_from_end_to_end_or_is_named_as_still(self):
        at = defaultdict(list)
        for i, link in enumerate(self.link):
            at[int(link)].append((int(self.oil["from"][i]), int(self.oil["to"][i])))
        crude_links = np.flatnonzero(self.net["layer"] == 1)
        self.assertEqual(sorted(at), crude_links.tolist())
        for parts in at.values():
            self.assertEqual((parts[0][0], parts[-1][1]), (0, 65535))
            self.assertEqual([a for _, a in parts[:-1]], [b for b, _ in parts[1:]])
        still = defaultdict(float)
        for k, link in enumerate(self.web.links):
            here = np.abs(self.flow[:, self.link == link])
            why = self.web.idle(k)
            self.assertEqual({tuple(self.head["still"][w - 1]) if w else None for w in self.oil["still"][self.link == link]}, {why})
            if why:
                self.assertEqual(here.max(), 0)
                still[why] += self.web.miles[k]
        said = {(s["name"], s["why"]): s["miles"] for s in self.facts["crude"]["still"]}
        self.assertEqual(said, {k: round(v, 1) for k, v in still.items()})
        self.assertAlmostEqual(sum(said.values()) + self.facts["crude"]["moving"] + self.facts["crude"]["unused"], self.facts["crude"]["miles"], delta=0.5)

    def test_what_comes_to_each_place_leaves_it_to_a_barrel_in_a_million(self):
        o, n = self.oil, self.head["places"]
        for m in range(13):
            net, through = np.zeros(n), np.zeros(n)
            for a, b, q in ((o["a"], o["b"], self.flow[m]), (o["hop_a"], o["hop_b"], self.hop[m])):
                np.add.at(net, a, -q)
                np.add.at(net, b, q)
                np.add.at(through, a, np.abs(q))
                np.add.at(through, b, np.abs(q))
            np.add.at(net, o["put_at"], self.put[m])
            np.add.at(through, o["put_at"], np.abs(self.put[m]))
            self.assertLessEqual((np.abs(net) - 1e-6 * through).max(), 1e-4)  # and a tenth of a barrel a day, for how the file rounds
        self.assertGreater(through.max(), 2000)

    def test_the_year_is_the_mean_of_its_days(self):
        days = np.array(crude.DAYS) / 365
        for v in (self.flow, self.canada, self.hop, self.put):
            np.testing.assert_allclose(v[0], days @ v[1:], atol=2e-3, rtol=1e-5)

    def test_no_line_has_more_than_it_can_carry_nor_goes_faster_than_ten_feet_a_second_without_a_paper(self):
        o = self.oil
        self.assertLessEqual((np.abs(self.flow) - o["most"] * (1 + 1e-6)).max(), 1e-3)
        for i in np.flatnonzero((o["paper"] == 0) & (o["most"] > 0)):
            k = int(o["link"][i])
            self.assertLessEqual(crude.speed(float(o["most"][i]), (int(o["wide"][i]),) if o["wide"][i] else crude.pipes(self.web, k)) / 0.3048, 10)

    def test_each_line_has_the_pipe_its_company_files(self):
        mixes = [tuple(x) for x in self.lines["mixes"]]
        n = 0
        for k, link in enumerate(self.web.links):
            filed = crude.FILED.get(int(self.web.feature[k]), (0, ()))[1]
            self.assertEqual(self.net["known"][link] == crude.FILING, bool(filed))
            if filed:
                n += 1
                mix = self.net["mix"][link]
                self.assertEqual(mixes[mix - 1] if mix else (self.net["inches"][link],) * self.net["strands"][link], tuple(sorted(filed, reverse=True)))
        self.assertGreater(n, 150)
        self.assertFalse((self.net["known"][self.net["layer"] != 1] == crude.FILING).any())

    def test_oil_that_lines_take_between_districts_is_what_the_accounts_say(self):
        o, home = self.oil, self.oil["district"]
        for m in range(13):
            into = np.zeros(6)
            for a, b, q in ((o["a"], o["b"], self.flow[m]), (o["hop_a"], o["hop_b"], self.hop[m])):
                x, y = home[a], home[b]
                here = (x != y) & (x > 0) & (y > 0)
                np.add.at(into, y[here], q[here])
                np.add.at(into, x[here], -q[here])
            for p, one in self.facts["crude"]["districts"].items():
                self.assertAlmostEqual(into[int(p)], one["lines"][m], delta=0.02)

    def test_only_lines_from_canada_come_from_abroad(self):
        """A line in Alaska's sea once counted as abroad, and its oil as Canada's."""
        o, home, into = self.oil, self.oil["district"], set()
        for a, b, link, q in zip(o["a"], o["b"], self.link, self.flow[0]):
            a, b = (a, b) if q > 0 else (b, a)
            if abs(q) > 1 and not home[a] and home[b]:
                into.add(int(self.net["feature"][link]))
        # Enbridge's Line 65, its line by Buffalo, Lakehead, Express, Keystone, Kiantone to Warren, Trans Mountain's to Puget Sound, and Alberta Clipper.
        self.assertEqual(into, {1, 2, 4, 45, 50, 75, 107, 179})

    def test_each_districts_account_closes_and_hardly_any_oil_has_no_way(self):
        gone = ("refined", "sent", "stored")
        for p, one in self.facts["crude"]["districts"].items():
            for m in range(13):
                self.assertAlmostEqual(sum(v[m] for k, v in one.items() if k not in gone), sum(one[k][m] for k in gone), delta=0.1)
            had = [one["pumped"][m] + one["landed"][m] + max(0, one["lines"][m]) for m in range(13)]
            self.assertLess(abs(one["missing"][0]), 0.02 * had[0])
            self.assertLess(max(abs(v) / h for v, h in zip(one["missing"], had)), 0.03)
        self.assertLess(self.facts["crude"]["other"], 0.01 * self.facts["crude"]["refined"])

    def test_every_published_limit_has_the_name_of_who_published_it(self):
        self.assertEqual({paper for _, paper in crude.CAPACITY.values()} - set(crude.PAPERS), set())
        o = self.oil
        for i, link in enumerate(self.link):
            f = int(self.net["feature"][link])
            counted = f in crude.CAPACITY or any(f in those for _, those in crude.TOGETHER.values())
            self.assertEqual(bool(o["paper"][i]), counted)
            if f in crude.CAPACITY and o["most"][i] and not o["wide"][i]:
                self.assertAlmostEqual(o["most"][i], crude.CAPACITY[f][0], places=3)

    def test_sizes_can_be_written_twice_and_are_the_same(self):
        with tempfile.TemporaryDirectory() as folder:
            for name in ("lines.bin.gz", "facts.json"):
                shutil.copy(f"{crude.DATA}/{name}", folder)
            crude.sizes(folder, self.web)
            with open(f"{folder}/lines.bin.gz", "rb") as a, open(f"{crude.DATA}/lines.bin.gz", "rb") as b:
                self.assertEqual(a.read(), b.read())


@unittest.skipUnless(TWIN and SOURCES, "NATIONAL_TWIN and NATIONAL_SOURCES are not set")
class Sourced(unittest.TestCase):
    def test_the_accounts_are_eias_by_month(self):
        with open(f"{crude.DATA}/facts.json") as f:
            districts = json.load(f)["crude"]["districts"]
        said = crude.account(TWIN)
        for p, one in districts.items():
            for k in ("adjusted", "blended", "landed", "refined", "sent", "stored"):
                np.testing.assert_allclose(one[k][1:], said[f"{k} P{p}"], atol=0.006)
        # What EIA says of the country, in another series of its own than the districts': pumped and refined, thousands of barrels a day.
        got, _ = crude.series(crude.glob.glob(f"{TWIN}/**/PET.zip", recursive=True)[0], ["MCRFPUS2", "MCRRIUS2"])
        for k, s in (("pumped", "MCRFPUS2"), ("refined", "MCRRIUS2")):
            np.testing.assert_allclose(sum(np.array(one[k][1:]) for one in districts.values()), got[s], rtol=0.003)

    def test_the_tables_still_name_the_lines_they_were_written_for(self):
        label = crude.named(TWIN)
        self.assertEqual(len(label), len({int(f) for f in crude.Web().feature}))
        with mock.patch.dict(crude.FILED, {47: (1, (36,), "Seaway")}), self.assertRaisesRegex(ValueError, "line 47"):
            crude.named(TWIN)
        with mock.patch.dict(crude.CAPACITY, {999: (1, "CER")}), self.assertRaisesRegex(ValueError, "999"):
            crude.named(TWIN)

    def test_nothing_held_out_moves_a_barrel(self):
        """Solves it again with the companies' barrel-miles ten times what they are, and notes every file and every series that is read on the way."""
        asked, opened, real, plain = set(), set(), crude.series, builtins.open
        with tempfile.TemporaryDirectory() as folder:
            for name in ("lines.bin.gz", "sites.json.gz"):
                shutil.copy(f"{crude.DATA}/{name}", folder)
            with open(f"{crude.DATA}/facts.json") as f:
                body = json.load(f)
            body.pop("crude")
            for c in body["companies"]:
                c["barrels_a_day"] = {k: 10 * v for k, v in (c.get("barrels_a_day") or {}).items()}
            with open(f"{folder}/facts.json", "w") as f:
                json.dump(body, f)

            def series(archive, wanted):
                asked.update(wanted)
                return real(archive, wanted)

            def note(path, *a, **k):
                opened.add(str(path))
                return plain(path, *a, **k)

            with mock.patch.object(crude, "series", series), mock.patch.object(builtins, "open", note):
                r = crude.solved(TWIN, SOURCES, folder)
            crude.written(r, folder)
            with gzip.open(f"{folder}/crude.bin.gz") as a, gzip.open(f"{crude.DATA}/crude.bin.gz") as b:
                self.assertEqual(a.read(), b.read())
        self.assertGreater(len(asked), 20)
        self.assertFalse(asked & set(crude.MOVES.values()))
        self.assertFalse([s for s in asked if s.startswith("MCRMP")])
        self.assertFalse([p for p in opened if "throughput" in p])


if __name__ == "__main__":
    unittest.main()
