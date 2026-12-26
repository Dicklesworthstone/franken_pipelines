"""The national gas network for one year: joined, tied, sized, loaded and solved. `build.py` packs it and `check.py` scores it."""
from collections import Counter
from functools import cache
from types import SimpleNamespace

import numpy as np

import facts
import model
import network
import ties
from names import FILED_BY, key

ROUNDS = 3  # sizes depend on flows and flows on sizes; after three rounds the score moves by less than a point


@cache
def joined(twin):
    """The gas lines joined and cut at their crossings. The same for every year."""
    lines = network.load(f"{twin}/Geography.sqlite")["gas"]
    nodes, links, report = network.join(lines)
    drawn = len(links)
    crossed = ties.crossings(nodes, links)
    states = facts.States(twin)
    return lines, nodes, links, report, drawn, crossed, states, states.of([n[:2] for n in nodes])


def build(twin, sources):
    lines, nodes, links, report, drawn, crossed, states, state = joined(twin)
    operator = np.array([key(lines[l[0]].operator) for l in links])
    code = {n: c for c, n in states.names.items()}
    listed = {(o, code[s], code[t]): c for (o, s, t), c in facts.capacities(twin).items() if s in code and t in code and c > 0}
    room = {}
    for (o, s, t), c in listed.items():
        pair = (o, min(s, t), max(s, t))
        room[pair] = max(room.get(pair, 0), c)
    gaps = ties.gaps(nodes, links, operator, state, list(room))
    far = ties.reach(nodes, links, [*crossed, *gaps])
    group = model.merged(len(nodes), [*crossed, *gaps, *far])
    count = int(group.max()) + 1
    a, b = group[[l[1] for l in links]], group[[l[2] for l in links]]
    miles = np.array([network.length(points) for *_, points in links])

    # Tied nodes are one place to the gas. A place counts as inside a state if any of its nodes is.
    first = np.zeros(count, int)
    first[group[::-1]] = np.arange(len(nodes))[::-1]
    group_state = state[first].copy()
    for n in np.flatnonzero(state != ""):
        if group_state[group[n]] == "":
            group_state[group[n]] = state[n]
    degree = np.bincount(np.concatenate([a, b]), minlength=count)
    year = facts.GasYear(twin)
    account = {s: year.account(s) for s in year.states if s not in ("AK", "HI")}
    stations = facts.stations(sources)
    stores, plants = facts.stores(twin), facts.plants(twin)
    piece = model.merged(count, zip(a, b))
    districts = facts.Districts(twin, stations)
    ends = np.flatnonzero((degree == 1) & (group_state != ""))
    made = {s: year.districts(s) for s in facts.DISTRICTS}
    rich = model.richness(group_state, {n: districts.of(group_state[n], nodes[first[n]][:2]) for n in ends}, ends, {s: parts for s, (parts, _) in made.items()})
    own = {o: np.unique(np.concatenate([a[operator == o], b[operator == o]])) for o in {f["key"] for f in stores} & set(operator)}

    def load(month=None):
        """What each place puts in on an average day of the year, or of one month."""
        gas = {s: year.account(s, month) for s in account}
        put, kinds, notes = model.place([nodes[i] for i in first], group_state, degree, group_state != "", gas, year.offshore(month), year.points(month), facts.PLACES, facts.SMALL, plants, stations, set(operator), stores, facts.DAYS[month - 1] if month else sum(facts.DAYS), own, rich)
        return model.level(put, piece), kinds, notes

    put, kinds, notes = load()
    each = [load(m) for m in range(1, 13)]
    months, notes["months off by"] = [m for m, *_ in each], [float(said["off by"]) for *_, said in each]

    reported = {k: v for (layer, k), v in facts.sizes(twin, states.names).items() if layer == "gas"}
    everyone = sum((facts.whole(v) for v in reported.values()), Counter())
    filer = [FILED_BY.get(o, o) for o in operator]
    owner, stocked = model.stocks(filer, states.of([network.halfway(points) for *_, points in links]), miles, reported, everyone)
    a_state, b_state = state[[l[1] for l in links]], state[[l[2] for l in links]]
    moving = a != b
    inches, strands, factor, last = np.full(len(links), 24.0), np.ones(len(links), int), np.ones(len(links)), None
    for r in range(ROUNDS):
        k = model.resistance(miles, inches, strands) / factor**2
        last, potential, solved = model.flows(count, a[moving], b[moving], k[moving], put, last)
        q = np.zeros(len(links))
        q[moving] = last
        if r < ROUNDS - 1:
            busy = np.abs(q) / model.DAY + model.designed(a, b, a_state, b_state, operator, miles, q, listed)
            inches, strands = model.diameters(busy, a, b, miles, owner, stocked)
            factor = model.border_factors(a, b, a_state, b_state, operator, inches, strands, room)
            inches, strands, factor = model.fitted(np.abs(q), inches, strands, factor, miles, owner, stocked)
    # A store gives back in winter what it took in over the summer, so over a year its line looks idle and gets a small pipe. A
    # line with no way round it is opened up for its busiest month. The others are left alone: there gas takes an easier way,
    # and a wider pipe would only draw it off the way it goes over the year.
    most = model.forced(count, a, b, months)
    one = most > 0
    inches[one], strands[one], factor[one] = model.fitted(most[one], inches[one], strands[one], factor[one], miles[one], owner[one], stocked)
    k = model.resistance(miles, inches, strands) / factor**2
    q[moving], potential, solved = model.flows(count, a[moving], b[moving], k[moving], put, last)
    return SimpleNamespace(lines=lines, nodes=nodes, links=links, drawn=drawn, report=report, crossed=crossed, gaps=gaps, far=far, states=states, state=state, operator=operator, group=group, count=count, a=a, b=b, a_state=a_state, b_state=b_state, group_state=group_state, miles=miles, put=put, kinds=kinds, notes=notes, months=months, year=year, stores=stores, stations=stations, made=made, known=owner != "", inches=inches, strands=strands, factor=factor, k=k, q=q, potential=potential, solved=solved, account=account, degree=degree, pipeline_fuel=year.pipeline_fuel())
