"""Tests of what each company filed at the state lines, and of the fit that uses it. Run: python3 -B -m unittest test_filings"""
import json
import os
import unittest
from collections import Counter
from types import SimpleNamespace

import numpy as np

import facts
import filings
import fit
import model
from network import MILE

TWIN, SOURCES = os.environ.get("NATIONAL_TWIN"), os.environ.get("NATIONAL_SOURCES")
DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national")


def sent(number, s, t, to, mcf, by="pipeline", kind="subnational"):
    return {"operator_id_eia": number, "operating_state": s, "recipient_location": t, "recipient_name": to, "volume_mcf": str(mcf), "mode_of_transportation": by, "recipient_location_type": kind}


def got(s, t, of, mcf):
    return {"operating_state": t, "supplier_location": s, "supplier_name": of, "volume_mcf": str(mcf)}


class Filings(unittest.TestCase):
    def test_a_sender_is_called_what_those_who_took_its_gas_call_it(self):
        filed = [sent("1OH", "OH", "IN", "rockies express pipeline limited liability company", 2_000_000), sent("1OH", "OH", "MI", "consumers energy company", 500_000)]
        # Indiana's filing of the same gas has the volume written another way. Michigan's is of another volume, so it says nothing of the sender.
        out = filings.transfers(filed, [got("OH", "IN", "rockies express pipeline limited liability company", "2000000.0"), got("OH", "MI", "somebody else", 499_999)])
        self.assertEqual(out, [("ROCKIES EXPRESS", "ROCKIES EXPRESS", "OH", "IN", 2000.0), ("ROCKIES EXPRESS", "CONSUMERS ENERGY", "OH", "MI", 500.0)])
        self.assertEqual([row[0] for row in filings.transfers(filed, [got("OH", "MI", "somebody else", 499_999), got("IN", "OH", "rockies express", 2_000_000)])], ["", ""])

    def test_only_gas_piped_between_the_lower_48_counts(self):
        rows = [
            sent("1", "OH", "IN", "acme", 9e6),
            sent("1", "IN", "OH", "acme", 8e6, by=""),  # not said how
            sent("1", "OH", "IN", "acme", 7e6, by="truck"),
            sent("1", "OH", "IN", "acme", 6e6, by="vessel"),  # as Alliance Pipeline has it in 2022
            sent("1", "WA", "CN", "acme", 5e6, kind="national_or_other"),
            sent("1", "WA", "MX", "acme", 5e6),  # a country that the table takes for a state
            sent("1", "LA", "FX", "acme", 4e6),
            sent("1", "AK", "WA", "acme", 3e6),
            sent("1", "OH", "OH", "acme", 2e6),
            sent("1", "OH", "IN", "acme", ""),
        ]
        self.assertEqual(filings.transfers(rows, []), [("", "ACME", "OH", "IN", 9000.0), ("", "ACME", "IN", "OH", 8000.0), ("", "ACME", "OH", "IN", 6000.0)])

    def test_names_as_the_form_has_them_find_the_company_on_the_map(self):
        for filed, on_map in (
            ("transcontinental gas pipeline company limited liability company", "TRANSCONTINENTAL"),
            ("texas gas transmission limited liability com", "TEXAS"),
            ("gulfstream natural gas system limited liabil", "GULFSTREAM MANAGEMENT SERVICES"),
            ("bhe gt&s limited liability company", "EASTERN STORAGE"),
            ("transcanada gas transmission nw", "GAS TRANSMISSION NORTHWEST"),
            ("rover pipeline company", "ROVER"),
        ):
            with self.subTest(filed):
                self.assertEqual(filings.who(filed), on_map)


class Carried(unittest.TestCase):
    def test_gas_filed_far_off_went_through_every_state_between(self):
        lines = {("T", "IN", "OH"), ("T", "IN", "KY"), ("T", "KY", "TN")}
        gas, because, left = filings.carried([("T", "T", "TN", "KY", 900.0), ("T", "T", "OH", "TN", 600.0)], lines)
        # South from Ohio, against what goes north out of Tennessee.
        self.assertEqual(gas, {("T", "IN", "OH"): -600.0, ("T", "IN", "KY"): 600.0, ("T", "KY", "TN"): -300.0})
        self.assertEqual(because["T", "KY", "TN"], {("KY", "TN"), ("OH", "TN")})
        self.assertEqual(left, [])

    def test_gas_that_is_filed_out_and_back_only_crosses_where_it_goes(self):
        """Rover files all its gas from West Virginia to Pennsylvania and from there to Ohio, but its lines run from both into Ohio."""
        gas, *_ = filings.carried([("R", "R", "WV", "PA", 987.0), ("R", "R", "PA", "OH", 987.0)], {("R", "PA", "WV"), ("R", "OH", "WV")})
        self.assertEqual(gas, {("R", "PA", "WV"): 0.0, ("R", "OH", "WV"): -987.0})

    def test_a_line_goes_under_the_sea_only_where_none_goes_by_land(self):
        filed = [("G", "G", "AL", "FL", 5.0)]
        self.assertEqual(filings.carried(filed, {("G", "AL", ""), ("G", "", "FL")})[0], {("G", "", "AL"): -5.0, ("G", "", "FL"): 5.0})
        self.assertEqual(filings.carried(filed, {("G", "AL", ""), ("G", "", "FL"), ("G", "AL", "GA"), ("G", "FL", "GA")})[0], {("G", "AL", "GA"): 5.0, ("G", "FL", "GA"): -5.0})

    def test_the_receivers_line_carries_it_where_the_sender_has_none_and_the_rest_is_left(self):
        gas, _, left = filings.carried([("A", "B", "OH", "MI", 7.0), ("C", "D", "OH", "MI", 3.0)], {("B", "MI", "OH")})
        self.assertEqual((gas, left), ({("B", "MI", "OH"): -7.0}, [("C", "OH", "MI", 3.0)]))

    def test_a_place_that_spans_a_border_is_crossed_too(self):
        # One link inside Ohio, ending at a place in Indiana. The next starts there, drawn from the Ohio side.
        first, last = np.array([0, 1]), np.array([1, 2])
        got = filings.over(first, last, ["OH", "OH"], ["OH", "IN"], ["OH", "IN", "IN"], [0, 1])
        self.assertEqual(got, [(0, "OH", "IN"), (1, "IN", "OH"), (1, "OH", "IN")])


class Small(fit.Net):
    """Two companies' lines from A to B side by side, and one of them on from B to C. 10 goes in at A; B uses 4 and C uses 6."""

    def __init__(self, truth, filed, because=None, lost=None, k=1.0, room=None):
        self.places, self.a, self.b = 3, np.array([0, 0, 1]), np.array([1, 1, 2])
        self.k, self.put = np.array([k, k, k]), np.array([10.0, -4.0, -6.0])
        self.moving, self.run, self.sign = np.arange(3), np.arange(3), np.ones(3, int)
        self.first, self.last, self.owner = self.a, self.b, ["X", "Y", "X"]
        self.group_put, self.group_state = self.put, np.array(["AA", "BB", "CC"])
        self.first_state, self.last_state = self.group_state[self.a], self.group_state[self.b]
        year = lambda v: v / model.M3S
        self.take({p: year(v) for p, v in truth.items()}, {o: year(v) for o, v in filed.items()}, because or {o: {o[1:]} for o in filed}, {p: year(v) for p, v in (lost or {}).items()}, {o: year(v) / 365 for o, v in (room or {}).items()})


class Fit(unittest.TestCase):
    truth, filed = {("AA", "BB"): 10.0, ("BB", "CC"): 6.0}, {("X", "AA", "BB"): 8.0, ("Y", "AA", "BB"): 2.0, ("X", "BB", "CC"): 6.0}

    def test_each_company_carries_what_it_filed(self):
        net = Small(self.truth, self.filed)
        alone, _ = net.solve(reports=False)
        np.testing.assert_allclose(alone, [5, 5, 6], atol=1e-4)
        q, drive = net.solve((), alone)
        np.testing.assert_allclose(q, [8, 2, 6], atol=0.01)
        self.assertGreater(drive[0], 0)
        self.assertLess(drive[1], 0)
        self.assertLess(fit.missed(net.by_company(q), net.filed), 0.001)
        self.assertAlmostEqual(fit.missed(net.by_company(alone), net.filed), 6 / 16, 4)

    def test_a_hidden_border_hides_the_totals_and_the_filings_that_have_to_do_with_it(self):
        net = Small(self.truth, self.filed)
        got, own = fit.hide(net, None, [("AA", "BB")])
        # Nothing left says that X carries more than Y, so friction alone shares the gas out.
        self.assertAlmostEqual(own["X", "AA", "BB"] * model.M3S, 5, 3)
        self.assertEqual(set(got), {("AA", "BB")})
        self.assertEqual(set(own), {("X", "AA", "BB"), ("Y", "AA", "BB")})
        # A figure at one border that was worked out from the filing for another goes with that one too.
        net = Small(self.truth, self.filed, {o: {o[1:], ("BB", "CC")} for o in self.filed})
        q, _ = net.solve([("BB", "CC")])
        np.testing.assert_allclose(q[:2], [5, 5], atol=1e-3)

    def test_what_is_said_of_a_hidden_border_owes_nothing_to_its_report(self):
        true = fit.hide(Small(self.truth, self.filed), None, [("AA", "BB")])
        false = fit.hide(Small({**self.truth, ("AA", "BB"): -90.0}, {**self.filed, ("X", "AA", "BB"): -50.0, ("Y", "AA", "BB"): -40.0}), None, [("AA", "BB")])
        self.assertEqual(true, false)

    def test_a_report_widens_a_line_only_where_the_fit_may_see_it(self):
        """X filed 8 of the 10 that crossed, on a line that carries 4 at the most that it may lose. Y's line may lose anything."""

        def net(truth, filed):
            small = Small(truth, filed)
            small.most = np.array([16.0, np.inf, np.inf])
            return small

        seen = net(self.truth, self.filed)
        q, _ = seen.solve()
        np.testing.assert_allclose(q, [8, 2, 6], atol=0.01)
        np.testing.assert_allclose(seen.wide, [2, 1, 1], atol=0.01)
        # With no report of it, friction shares the gas out, and that takes less.
        blind = net(self.truth, self.filed)
        q, _ = blind.solve([("AA", "BB")])
        np.testing.assert_allclose(q[:2], [6, 4], atol=0.01)
        np.testing.assert_allclose(blind.wide, [1.5, 1, 1], atol=0.01)
        false = net({**self.truth, ("AA", "BB"): -90.0}, {**self.filed, ("X", "AA", "BB"): -50.0, ("Y", "AA", "BB"): -40.0})
        np.testing.assert_array_equal(false.solve([("AA", "BB")])[0], q)
        np.testing.assert_array_equal(false.wide, blind.wide)

    def test_a_company_carries_no_more_than_eia_lists_unless_it_says_so_itself(self):
        room = {("X", "AA", "BB"): 3.0, ("Z", "AA", "BB"): 1.0}
        # It filed 8, so the listing of 3 is out of date.
        told = Small(self.truth, self.filed, room=room)
        np.testing.assert_allclose(told.solve()[0], [8, 2, 6], atol=0.01)
        # Where that is hidden the listing is all there is to go by, whatever was filed.
        held = told.solve([("AA", "BB")])[0]
        np.testing.assert_allclose(held, [3, 7, 6], atol=0.01)
        other = Small(self.truth, {**self.filed, ("X", "AA", "BB"): 9.5}, room=room)
        np.testing.assert_array_equal(other.solve([("AA", "BB")])[0], held)
        # Without the reports only friction counts.
        np.testing.assert_allclose(told.solve(reports=False)[0], [5, 5, 6], atol=1e-4)

    def test_limits_that_are_not_reached_change_nothing(self):
        free = Small(self.truth, self.filed).solve()[0]
        roomy = Small(self.truth, self.filed, room={("X", "AA", "BB"): 8.3, ("Y", "AA", "BB"): 2.1}).solve()[0]
        np.testing.assert_allclose(roomy, free, rtol=1e-6)
        np.testing.assert_allclose(roomy, [8, 2, 6], atol=0.01)

    def test_the_page_is_told_of_the_same_limits(self):
        room = {("X", "AA", "BB"): 3.0, ("Y", "AA", "BB"): 5.0, ("Z", "AA", "BB"): 1.0}
        net = Small(self.truth, self.filed, room=room)
        net.sign = np.array([1, -1, 1])  # Y's run is drawn from B to A
        net.take(net.truth, net.filed, net.because, {}, {o: v / model.M3S / 365 for o, v in room.items()})
        listed, f = net.bounds()
        self.assertEqual(listed, [("X", "AA", "BB"), ("Y", "AA", "BB")])
        np.testing.assert_array_equal(f["border"], [0, 1])
        np.testing.assert_array_equal(f["across"], [1, -2])
        # X filed 8, which is more than its listing, and Y filed 2, which is less. Z has no line there.
        np.testing.assert_allclose(f["room"], [8, 5])

    def test_a_filing_pulls_no_harder_than_a_total_where_the_reports_leave_gas_out(self):
        """X filed 2 of the 10 that crossed, and nobody the rest. Y's line needn't be made to take all of that."""
        k = 2e10  # friction that counts beside the weights
        whole = Small({("AA", "BB"): 10.0}, {("X", "AA", "BB"): 2.0}, k=k)
        short = Small({("AA", "BB"): 10.0}, {("X", "AA", "BB"): 2.0}, lost={("AA", "BB"): 8.0}, k=k)
        self.assertEqual((whole.short, short.short), (set(), {("AA", "BB")}))
        self.assertAlmostEqual(short.raw["AA", "BB"] * model.M3S, 2, 9)
        strict, eased = whole.solve()[0], short.solve()[0]
        self.assertLess(strict[0], 2.5)
        self.assertGreater(eased[0], strict[0] + 1)
        # A filing for another border keeps its weight.
        other = Small({("AA", "BB"): 10.0}, {("X", "AA", "BB"): 2.0}, lost={("BB", "CC"): 8.0}, k=k)
        np.testing.assert_allclose(other.solve()[0], strict, rtol=1e-9)

    def test_a_network_fresh_from_the_build_is_fitted_like_the_one_on_the_page(self):
        """`years.py` scores other years with it. The second link joins a place to itself, and carries nothing."""
        small = Small(self.truth, self.filed)
        a, b = np.array([0, 0, 0, 1]), np.array([1, 0, 1, 2])
        n = SimpleNamespace(miles=np.full(4, 40.0), limit=np.full(4, 1000.0), known=np.array([1, 0, 2, 4]), a=a, b=b, k=np.ones(4), put=small.put, count=3, group_state=small.group_state, room={}, a_state=small.group_state[a], b_state=small.group_state[b], operator=np.array(["X", "X", "Y", "X"]))
        built = fit.Built(n, small.truth, [("X", "X", "AA", "BB", 8 / model.M3S), ("Y", "Y", "AA", "BB", 2 / model.M3S), ("X", "X", "BB", "CC", 6 / model.M3S)], {})
        self.assertEqual((built.filed, built.pairs), (small.filed, small.pairs))
        # Only the first line's size is a guess, so no other may be made wider.
        np.testing.assert_allclose(built.most, [40 * model.CLOSEST, np.inf, np.inf])
        np.testing.assert_allclose(built.solve()[0], small.solve()[0], rtol=1e-9)

    def test_the_misses_are_added_up_over_what_was_filed(self):
        self.assertAlmostEqual(fit.missed({"a": 5.0, "b": -1.0}, {"a": 4.0, "b": -4.0, "c": 100.0}), 4 / 8)


class Shipped(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with open(f"{DATA}/facts.json") as f:
            cls.facts = json.load(f)
        cls.filed = {(f["who"], f["from"], f["to"]): f for f in cls.facts["filed"]}
        cls.checks = cls.facts["checks"]["filed"]

    def test_nearly_all_the_gas_filed_is_on_a_line_of_the_company_that_filed_it(self):
        self.assertGreater(self.checks["carried"], 0.95)
        self.assertGreater(len(self.filed), 250)
        self.assertTrue(all(f["links"] for f in self.filed.values()))

    def test_the_flows_on_the_page_are_the_ones_filed(self):
        net = fit.Shipped(DATA)
        said = net.by_company(net.arrays["flow"].astype(float))
        self.assertAlmostEqual(fit.missed(said, net.filed), self.checks["fitted_error"], 4)
        self.assertLess(self.checks["fitted_error"], 0.10)
        for f in self.facts["filed"]:
            self.assertAlmostEqual(said[f["who"], f["from"], f["to"]] / 1000, f["solved"], 2)

    def test_no_estimated_pipe_is_too_thin_for_the_gas_it_carries(self):
        """One station every 40 miles is enough on all of them, at the most that each may hold. Pipes on a public list stay as they are listed."""
        net = fit.Shipped(DATA)
        f, l, on = net.arrays, net.lines, net.moving
        self.assertLess((f["k"] * f["flow"].astype(float) ** 2 / net.most).max(), 1.02)
        wide = f["wide"] > 1
        self.assertGreater(wide.sum(), 100)
        self.assertTrue((l["known"][on][wide[net.run[on]]] < facts.TEXAS).all())
        # Each run holds what the sizes on the map do.
        inches, strands, miles = (l[name][on].astype(float) for name in ("inches", "strands", "miles"))
        mix = fit.unlike(net.lines_head, l, on)
        across = np.where(mix.any(1), (model.bore(mix) ** 2 * (mix > 0)).sum(1), model.bore(inches) ** 2 * strands)
        holds = across * np.pi / 4 * np.maximum(miles / 1000, model.SHORTEST) * MILE
        drawn = np.bincount(net.run[on], np.ones(len(on)), len(f["k"])) > 0
        np.testing.assert_allclose(np.bincount(net.run[on], holds, len(f["k"]))[drawn], f["volume"][drawn], rtol=0.01, atol=30)

    def test_a_line_whose_pipes_are_not_alike_carries_no_more_than_they_do(self):
        net = fit.Shipped(DATA)
        f, l, on = net.arrays, net.lines, net.moving
        mix, lone = fit.unlike(net.lines_head, l, on), np.bincount(net.run[on], minlength=len(net.arrays["k"]))[net.run[on]] == 1
        pick = mix.any(1) & lone
        self.assertGreater(pick.sum(), 200)
        inches, strands, miles = (l[name][on][pick].astype(float) for name in ("inches", "strands", "miles"))
        self.assertTrue(((mix[pick, 0] == inches) & ((mix[pick] > 0).sum(1) == strands)).all())
        # At the least, it resists as they do side by side.
        least = model.resistance(miles / 1000, inches, strands) / model.together(mix[pick], inches) ** 2
        self.assertGreater((f["k"][net.run[on][pick]] / least).min(), 0.99)

    def test_no_company_carries_more_over_a_border_than_eia_lists_it_for(self):
        net = fit.Shipped(DATA)
        self.assertGreater(len(net.room), 250)
        over = {}
        for (o, s, t), room, got in zip(net.room, net.room.values(), np.abs(net.held @ net.arrays["flow"].astype(float))):
            if got > 1.05 * max(room, abs(net.filed.get((o, s, t), 0))):
                over[o, s, t] = round((got - room) / 365)
        # Million cubic feet a day. These few are the only way to some of the gas that is used beyond them.
        self.assertLessEqual(len(over), 12, over)
        self.assertLess(sum(over.values()), 600, over)

    def test_the_page_has_the_limits_that_the_fit_kept_to(self):
        net = fit.Shipped(DATA)
        listed, bounds = net.bounds()
        for name, want in bounds.items():
            np.testing.assert_allclose(net.arrays[name], want, rtol=1e-6)
        rooms = {(r["who"], r["from"], r["to"]): r for r in self.facts["rooms"] if "border" in r}
        self.assertGreater(len(rooms), 250)
        self.assertEqual([rooms[o]["border"] for o in listed], list(range(len(rooms))))
        for o, r in rooms.items():
            self.assertTrue(r["links"] and r["links"] == self.filed.get(o, r)["links"], o)
        # The one that everyone asks about files nothing, and was built for two billion cubic feet a day.
        self.assertAlmostEqual(float(net.arrays["room"][rooms["MOUNTAIN VALLEY", "VA", "WV"]["border"]]) / (365 * model.M3S), 2000, delta=1)
        f, said = net.arrays, np.zeros(len(listed))
        np.add.at(said, f["border"], np.sign(f["across"]) * f["flow"][np.abs(f["across"]) - 1])
        self.assertLessEqual((np.abs(said) > 1.05 * f["room"]).sum(), 12)

    def test_every_place_has_a_way_out_for_its_busiest_month(self):
        """Over a year a gas store's lines look idle. Clay Basin gives back half a billion cubic feet a day in January, and once had a 4-inch pipe and a 10-inch one."""
        net = fit.Shipped(DATA)
        # As they were sized: at 1,000 lb/in², before anything was known of a lower limit.
        room = np.sqrt(model.losing(net.long, 1000, np.isfinite(net.most)) / net.arrays["k"])
        months = fit.unpack(f"{DATA}/months.bin.gz")[1]["put"].reshape(-1, 12).T
        need = model.squeezed(months.shape[1], net.arrays["a"].astype(int), net.arrays["b"].astype(int), room, np.isfinite(room), months)
        self.assertLess((need / room).max(), 2)

    def test_the_filings_help_with_borders_that_were_hidden(self):
        self.assertLess(self.checks["error"], self.checks["physics_error"])
        said = {o: f["hidden"] for o, f in self.filed.items() if "hidden" in f}
        self.assertGreater(len(said), 0.95 * len(self.filed))

    def test_lines_run_the_way_their_owners_filed(self):
        day = lambda who, s, t: (self.filed[who, s, t]["filed"] / 0.365, self.filed[who, s, t]["solved"] / 0.365)
        # Million cubic feet a day in 2025, from the first state to the second.
        for who, s, t, filed in (("TUSCARORA", "CA", "OR", -135), ("ROCKIES EXPRESS", "IN", "OH", -1928), ("TEXAS EASTERN", "OH", "WV", -2612), ("GAS TRANSMISSION NORTHWEST", "CA", "OR", -1454), ("MIDCONTINENT EXPRESS", "AL", "MS", -491)):
            with self.subTest(who):
                said, solved = day(who, s, t)
                self.assertAlmostEqual(said, filed, delta=1)
                self.assertAlmostEqual(solved, filed, delta=0.1 * abs(filed) + 40)

    @unittest.skipUnless(TWIN and SOURCES, "NATIONAL_TWIN and NATIONAL_SOURCES don't say where the sources are")
    def test_the_filings_add_up_to_the_totals_that_eia_publishes(self):
        """In all four years, within a hundredth or 5 million cubic feet, at all but a few borders where a truck took what little there was."""
        code, now = {n: c for c, n in facts.States(TWIN).names.items()}, facts.YEAR
        self.addCleanup(setattr, facts, "YEAR", now)
        for facts.YEAR in (2022, 2023, 2024, 2025):
            with self.subTest(facts.YEAR):
                eia, piped = Counter(), Counter()
                for (x, y), (v, _) in facts.state_flows(TWIN).items():
                    if x in code and y in code and x != y and "AK" not in (code[x], code[y]):
                        s, t = code[x], code[y]
                        eia[min(s, t), max(s, t)] += (v or 0) * (1 if s < t else -1)
                for *_, s, t, v in filings.read(SOURCES, facts.YEAR):
                    piped[min(s, t), max(s, t)] += v if s < t else -v
                self.assertEqual(set(piped) - set(eia), set())
                off = {p: v for p, v in eia.items() if abs(piped[p] - v) > 0.01 * abs(v) + 5}
                self.assertLessEqual(len(off), 9)
                self.assertLess(max(map(abs, off.values())), 4000)  # million cubic feet a year

    def test_nothing_else_reads_the_filings(self):
        """They never size a pipe or place gas: the modules that do can't even see them."""
        home = os.path.dirname(os.path.abspath(__file__))
        for name in ("gasnet", "model", "facts", "ties", "check", "network"):
            with open(f"{home}/{name}.py") as f:
                self.assertNotIn("filings", f.read(), name)


if __name__ == "__main__":
    unittest.main()
