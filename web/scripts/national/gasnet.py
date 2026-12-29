"""The national gas network for one year: joined, tied, sized, loaded and solved. `build.py` packs it and `check.py` scores it."""
from collections import Counter
from functools import cache
from types import SimpleNamespace

import numpy as np

import facts
import model
import network
import pressures
import ties
from names import FILED_BY, key

ROUNDS = 3  # sizes depend on flows and flows on sizes; after three rounds the score moves by less than a point
MISLISTED = 1.5  # a listed pipe that has to carry this many times what it can is not the whole of its line


@cache
def joined(twin):
    """The gas lines joined and cut at their crossings. The same for every year."""
    lines = network.drawing(f"{twin}/Geography.sqlite")["gas"]
    nodes, links, report = network.join(lines)
    drawn = len(links)
    crossed = ties.crossings(nodes, links)
    owner = [key(l.operator) for l in lines]
    met = ties.meetings(nodes, links, lines, network.meetings() + ties.ends(nodes, links, [owner[l[0]] for l in links]))
    ended = ties.endings(nodes, links, [owner[l[0]] for l in links])
    states = facts.States(twin)
    return lines, nodes, links, report, drawn, crossed, met, ended, states, states.of([n[:2] for n in nodes])


def there(lines, links, year):
    """Which links carried gas all through a year. EIA doesn't say when a line of its own was built."""
    return np.array([lines[l[0]].since <= year <= lines[l[0]].until for l in links])


def build(twin, sources):
    lines, nodes, links, report, drawn, crossed, met, ended, states, state = joined(twin)
    # A line that wasn't there yet ties nothing together, and the cuts it made in others are undone.
    then = there(lines, links, facts.YEAR)
    at = {n for l, was in zip(links, then) if was for n in l[1:3]}
    crossed, met, ended = ([t for t in found if t[0] in at and t[1] in at] for found in (crossed, met, ended))
    pieces = ties.uncut(nodes, links, then, {n for t in (*crossed, *met, *ended) for n in t})
    longest = [max(p, key=lambda i: network.length(links[i][3])) for p in pieces]
    sizes = [v[longest] for v in facts.listed("gas", links)]
    links = [ties.healed([links[i] for i in p], lines) for p in pieces]
    # Without the ends of those lines, every place has the number it would have if they had never been drawn.
    used = sorted({n for l in links for n in l[1:3]})
    number = {n: k for k, n in enumerate(used)}
    nodes, state = [nodes[n] for n in used], state[used]
    links = [(line, number[m], number[n], points) for line, m, n, points in links]
    crossed, met, ended = ([(number[m], number[n]) for m, n in found] for found in (crossed, met, ended))
    operator = np.array([key(lines[l[0]].operator) for l in links])
    code = {n: c for c, n in states.names.items()}
    listed = {(o, code[s], code[t]): c for (o, s, t), c in facts.capacities(twin).items() if s in code and t in code and c > 0}
    room = {}
    for (o, s, t), c in listed.items():
        pair = (o, min(s, t), max(s, t))
        room[pair] = max(room.get(pair, 0), c)
    gaps = ties.gaps(nodes, links, operator, state, list(room))
    far = ties.reach(nodes, links, [*crossed, *met, *ended, *gaps])
    group = model.merged(len(nodes), [*crossed, *met, *ended, *gaps, *far])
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
    joints = (degree[a] > 2).astype(int) + (degree[b] > 2)
    year = facts.GasYear(twin)
    account = {s: year.account(s) for s in year.states if s not in ("AK", "HI")}
    stations = facts.stations(sources)
    stores, plants = facts.stores(twin), facts.plants(twin)
    piece = model.merged(count, zip(a, b))
    districts = facts.Districts(twin, stations)
    ends = np.flatnonzero((degree == 1) & (group_state != ""))
    made = {s: year.districts(s) for s in facts.DISTRICTS}
    # Where a public list gives a line's size, that is its size. The rest are worked out below from what each operator reports.
    real, side, over, by = sizes
    sized, guess = real > 0, real == 0
    wide, most = model.outlets(count, a, b, group_state, ends, real, side, over)
    rich = model.richness(group_state, {n: districts.of(group_state[n], nodes[first[n]][:2]) for n in ends}, ends, {s: parts for s, (parts, _) in made.items()}, wide)
    own = {o: np.unique(np.concatenate([a[operator == o], b[operator == o]])) for o in {f["key"] for f in stores} & set(operator)}

    def load(month=None):
        """What each place puts in on an average day of the year, or of one month."""
        gas = {s: year.account(s, month) for s in account}
        put, kinds, notes = model.place([nodes[i] for i in first], group_state, degree, group_state != "", gas, year.offshore(month), year.points(month), facts.PLACES, facts.SMALL, plants, stations, set(operator), stores, facts.DAYS[month - 1] if month else sum(facts.DAYS), own, rich, wide, most)
        return model.level(put, piece), kinds, notes

    put, kinds, notes = load()
    each = [load(m) for m in range(1, 13)]
    months, notes["months off by"] = [m for m, *_ in each], [float(said["off by"]) for *_, said in each]

    reported = {k: v for (layer, k), v in facts.sizes(twin, states.names).items() if layer == "gas"}
    everyone = sum((facts.whole(v) for v in reported.values()), Counter())
    filer = [FILED_BY.get(o, o) for o in operator]
    owner, stocked = model.stocks(filer, states.of([network.halfway(points) for *_, points in links]), miles, reported, everyone)
    # Gas that has no way round a line has to cross it, whatever the pipes are like. A listed pipe far too small for that is not the
    # whole of the line, and its size is worked out as if none were listed.
    alone = model.forced(count, a, b, months)
    room_for = np.full(len(links), np.inf)
    room_for[sized] = model.room(real[sized], side[sized], over[sized])
    notes["listed too small"] = int((alone > MISLISTED * room_for).sum())
    sized &= alone <= MISLISTED * room_for

    def pressed(inches):
        """The most pressure each line may hold, in lb/in². Which documents speak for it depends on how wide it is."""
        limit, *_ = pressures.limits(links, a, b, miles, inches, operator, sources)
        return np.where(limit, limit, model.USUAL)

    def given(stocked):
        """The listed pipe that is left, and what it leaves each company for its other lines."""
        lone, many, part = np.where(sized, real, 0), np.where(sized, side, 1), np.where(sized, over, 1.0)
        return ~sized, lone, many, part, model.left(stocked, owner, miles, lone, many)

    everything = stocked
    guess, real, side, over, stocked = given(everything)
    a_state, b_state = state[[l[1] for l in links]], state[[l[2] for l in links]]
    moving = a != b
    inches, strands, factor, last = np.where(sized, real, 24.0), side.copy(), over.copy(), None
    # Where a line's pipes aren't alike, `mix` has the size of each, `inches` that of the widest, and `part` what they carry of as many like it.
    mix, part = np.zeros((len(links), 4)), np.ones(len(links))

    def widened(which, flow):
        """Gives these links the pipe that such a flow needs. Pipes that aren't alike stay where they are enough. Where they aren't, as many like
        the thinnest of them take their place, and grow from there."""
        which = np.flatnonzero(which)
        short = (flow[which] > model.room(inches[which], strands[which], factor[which], limit[which])) | (factor[which] > part[which] * (1 + 1e-9))
        which = which[short | ~mix[which].any(1)]
        unlike = which[mix[which].any(1)]
        thin = model.thinnest(mix[unlike])
        factor[unlike] *= model.together(mix[unlike], thin) / part[unlike]
        inches[unlike], part[unlike], mix[unlike] = thin, 1, 0
        inches[which], strands[which], factor[which] = model.fitted(flow[which], inches[which], strands[which], factor[which], miles[which], owner[which], stocked, limit[which])

    for r in range(ROUNDS):
        k = model.resistance(miles, inches, strands, joints) / factor**2
        last, potential, solved = model.flows(count, a[moving], b[moving], k[moving], put, last)
        q = np.zeros(len(links))
        q[moving] = last
        if r < ROUNDS - 1:
            # A size that is only listed for the rest of a line is a guess here, and gives way where more gas comes than such a pipe can carry.
            wrong = model.overrun(np.abs(q), room_for, sized & (by == facts.SAME))
            notes["rest of a line too small"] = notes.get("rest of a line too small", 0) + int(wrong.sum())
            sized &= ~wrong
            guess, real, side, over, stocked = given(everything)
            busy = np.abs(q) / model.DAY + model.designed(a, b, a_state, b_state, operator, miles, q, listed)
            mix[:], part[:] = 0, 1
            mix[guess] = model.lanes(busy[guess], a[guess], b[guess], miles[guess], owner[guess], stocked)
            inches[guess], strands[guess] = mix[guess, 0], (mix[guess] > 0).sum(1)
            part[guess] = model.together(mix[guess], inches[guess])
            mix[((mix == 0) | (mix == mix[:, :1])).all(1)] = 0
            limit = pressed(inches)
            built = model.designed(a, b, a_state, b_state, operator, miles, q, listed, model.resistance(miles, inches, strands, joints))
            factor = np.where(sized, over, model.factors(a, b, a_state, b_state, operator, inches, strands, room, limit, built, part))
            widened(guess, np.abs(q))
    # A store gives back in winter what it took in over the summer, so over a year its lines look idle and get small pipes. Where a
    # month's gas can't get through, they are opened up just enough. The others are left alone: there gas takes an easier way, and
    # a wider pipe would only draw it off the way it goes over the year.
    need = model.squeezed(count, a, b, model.room(inches, strands, factor, limit) * np.where(guess, 1, MISLISTED), guess, months)
    one = need > 0
    widened(one, need)
    notes["opened for a busy month"] = int(one.sum())
    k = model.resistance(miles, inches, strands, joints) / factor**2
    q[moving], potential, solved = model.flows(count, a[moving], b[moving], k[moving], put, last)
    return SimpleNamespace(lines=lines, nodes=nodes, links=links, origin=np.array(longest), drawn=drawn, report=report, crossed=crossed, met=met, ended=ended, gaps=gaps, far=far, states=states, state=state, operator=operator, group=group, count=count, a=a, b=b, a_state=a_state, b_state=b_state, group_state=group_state, miles=miles, put=put, room=room, kinds=kinds, notes=notes, months=months, year=year, stores=stores, stations=stations, made=made, known=np.where(sized, by, owner != ""), inches=inches, strands=strands, mix=mix, factor=factor, k=k, q=q, potential=potential, solved=solved, account=account, degree=degree, pipeline_fuel=year.pipeline_fuel())
