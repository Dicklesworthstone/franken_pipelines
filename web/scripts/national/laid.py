"""The real sizes of the national map's lines, where a public list has them.

    python3 -B web/scripts/national/laid.py TWIN SOURCES [OUT]

Texas's Railroad Commission, BSEE and BOEM list the diameter of every pipeline they oversee. `finer.py` finds which of those are the
national map's own lines. This reads each such line's size from them: how wide its pipes are, how many run side by side, and what they
carry together where they differ along the way.

Writes web/data/national/listed.json.gz, which `build.py`, `gasnet.py` and `check.py` read. Run it again when EIA's drawing changes or
the lists do. It takes some minutes.
"""
import gzip
import json
import os
import sys
from collections import Counter, defaultdict

import numpy as np

import facts
import gasnet
import model
import network
from names import key

HERE = os.path.dirname(os.path.abspath(__file__))
STRETCH = 10  # samples of 200 m: a line's size is read for each two kilometres of it
# Lines that EIA drew kilometres off, or among others that run beside them, so that only the name tells which listed line they are: {(product, operator or label): what `finer.SYSTEMS` calls it}.
CALLED = {
    ("gas", "Gulf Coast Express"): "Gulf Coast Express", ("gas", "Comanche Trail Pipeline"): "Comanche Trail", ("gas", "Roadrunner"): "Roadrunner",
    ("gas", "Roadrunner Eastbound"): "Roadrunner",  # which EIA draws once for each way that its gas can go
    ("crude", "Gray Oak Pipeline"): "Gray Oak", ("crude", "EPIC Crude Pipeline"): "EPIC Crude",
    ("hgl", "Sand Hills"): "Sand Hills", ("hgl", "Shin Oak Pipeline"): "Shin Oak", ("hgl", "Texas Express NGL Pipeline"): "Texas Express", ("hgl", "Southern Hills"): "Southern Hills",
}
NOMINAL = {1.32: 1, 2.38: 2, 2.88: 2.5, 3.5: 3, 4.5: 4, 5.56: 5, 6.63: 6, 7.63: 7, 8.63: 8, 9.63: 9, 10.75: 10, 11.75: 11, 12.75: 12}


def nominal(across):
    """A pipe's nominal size from its outside diameter in inches. The two are the same from 14 inches up."""
    near = min(NOMINAL, key=lambda d: abs(d - across))
    return NOMINAL[near] if abs(near - across) < 0.07 else round(across)


def together(found, count):
    """One line's pipes from the sizes seen along it: the nominal size, how many side by side, and by how much those together carry
    more or less than that. `found` is [(sample number along the line, nominal size, which listed line)] for every 200 m of listed pipe
    beside it, and `count` is how many samples the line itself has. None where less than half of it has a listed pipe."""
    if not found or not count:
        return None
    where, size, line = np.array(found, float).T
    parts = max(1, round(count / STRETCH))
    long = np.bincount(np.arange(count) * parts // count, minlength=parts)
    sizes, which = np.unique(size, return_inverse=True)
    cell = (where.astype(int) * parts // count) * len(sizes) + which
    many = np.bincount(cell, minlength=parts * len(sizes)).reshape(parts, -1) / long[:, None]
    # The drawn line and the listed one don't wind alike, so a stretch rarely has just as many samples of a pipe as of the line. And past
    # the end of a short line, more of the same pipe still counts as beside it. So there are never more pipes than listed lines.
    each = np.bincount(np.unique(np.column_stack([cell, line]), axis=0)[:, 0].astype(int), minlength=parts * len(sizes)).reshape(parts, -1)
    pipes = np.minimum(np.maximum(np.rint(many), many >= 0.4), each)
    # What a pipe carries goes by its bore to the power 2.5. Pipes side by side add up.
    one = model.bore(sizes) ** 2.5
    wide = pipes @ one
    seen = wide > 0
    if long[seen].sum() < 0.5 * count:
        return None
    # A small lateral that runs along a trunk line for a way is not a narrow place in it.
    seen &= wide > np.median(wide[seen]) / 3
    # Stretches in a row each take their share of the pressure, so the narrow ones count for most.
    whole = np.average(wide[seen] ** -2.0, weights=long[seen]) ** -0.5
    # The size to name is the widest that the line has along a good part of it, unless the whole carries far less than such a pipe.
    share = (pipes[seen] > 0).T @ long[seen] / long[seen].sum()
    fits = np.flatnonzero((share >= min(0.4, share.max())) & (one < 2 * whole))
    k = fits[-1] if len(fits) else int(np.abs(np.log(one / whole)).argmin())
    # And the number is that of the pipes that lie side by side along the better half of it, less any that are small beside this one.
    beside = pipes[seen][:, one > one[k] / 4].sum(1)
    order = np.argsort(beside)
    side = max(1, int(beside[order][np.searchsorted(np.cumsum(long[seen][order]), long[seen].sum() / 2)]))
    return float(sizes[k]), side, float(whole / (side * one[k]))


def filled(size, a, b, operator, miles):
    """Sizes for the links too short for a listed line to be told beside them: what the same company's lines at both ends have."""
    size = list(size)
    for _ in range(4):
        ends = defaultdict(list)
        for i, q in enumerate(size):
            if q:
                for place in {a[i], b[i]}:
                    ends[operator[i], place].append(q)
        new = {}
        for i in np.flatnonzero(np.asarray(miles) < 1):
            if size[i] is None and a[i] != b[i]:
                here, there = ends.get((operator[i], a[i])), ends.get((operator[i], b[i]))
                if here and there:
                    can = lambda q: q[0] ** 2.5 * q[1] * q[2]
                    new[i] = min(max(here, key=can), max(there, key=can), key=can)
        if not new:
            break
        for i, q in new.items():
            size[i] = q
    return size


def alike(size, found, samples, feature, states, miles):
    """Sizes for the links that no list has, on a line that EIA draws as one and that is all of one size where a list has it: {link: size}.

    EIA's sketch often strays too far from the filed route to be matched. A line needs a quarter of its length listed, and nine tenths of
    that in one size. Tried on 9,074 miles of lines listed all along, with half or more of each hidden, the rule gave 92% of the hidden miles
    their very size and 95% one within a quarter of it."""
    whole, out = defaultdict(list), {}
    for i, f in enumerate(feature):
        if states[i] in ("TX", ""):
            whole[f].append(i)
    for mine in whole.values():
        seen = sum(len({q[0] for q in found.get(i, [])}) for i in mine)
        many = Counter(q[1] for i in mine for q in found.get(i, []))
        if not many or seen < 0.25 * sum(samples.get(i, 0) for i in mine):
            continue
        (d, n), = many.most_common(1)
        if n < 0.9 * sum(many.values()):
            continue
        side = Counter()
        for i in mine:
            if size[i] and size[i][0] == d:
                side[size[i][1]] += miles[i]
        out.update({i: (float(d), side.most_common(1)[0][0] if side else 1, 1.0) for i in mine if size[i] is None})
    return out


def called(line):
    """The name in the public list of a line of the national map, where that is how it is known."""
    return line.system or CALLED.get((line.layer, line.operator)) or CALLED.get((line.layer, line.label)) or ""


def mapped(twin):
    """The national map's links as `build.py` numbers them: {product: (lines, links, the state of each link)}."""
    lines, nodes, links, *_, states, state = gasnet.joined(twin)
    out = {"gas": (lines, links, [state[a] or state[b] for _, a, b, _ in links])}
    for layer, lines in network.drawing(f"{twin}/Geography.sqlite").items():
        if layer != "gas":
            nodes, links, _ = network.join(lines)
            _, links, _, state = network.at_borders(nodes, links, states)
            out[layer] = lines, links, list(state)
    return out


def working(found):
    """The listed lines that are open, end to end: [(what the list says, points in metres)]."""
    import finer

    return [(row, line) for row, paths in found.items() if finer.is_open(row) for line in finer.joined(paths)]


def lists(sources):
    """The lines of both lists that are open: {the state it covers, "" for federal waters: [(what the list says, points in metres)]}."""
    import finer  # it reads what build.py writes, and build.py reads what this writes

    finer.fetch(sources)
    out = {}
    for folder, reads, state in (("texas-pipelines", finer.texan, "TX"), ("offshore-pipelines", finer.offshore, "")):
        found, _ = finer.records(sources, folder, reads)
        out[state] = working(found)
    return out


def beside(listed, layer, lines, links, states):
    """What listed pipe stands beside each link of a product: ({link: [(sample along it, nominal size, which listed line)]}, {link: the list that has
    most of it, by the state it covers}, {link: how many samples it has})."""
    import finer

    p, shapes = finer.PRODUCTS.index(layer), [finer.albers(*np.array(points)[:, :2].T) for *_, points in links]
    alive = [i for i, s in enumerate(shapes) if len(s) > 1 and np.any(s[0] != s[-1])]
    names = [finer.spoken(lines[links[i][0]].operator) or "Company not named on the map" for i in alive]
    found, by, samples = defaultdict(list), defaultdict(lambda: defaultdict(int)), {}
    for state, all_of_it in listed.items():
        some = [(row, line) for row, line in all_of_it if row[2] == p and row[5]]
        if not some:
            continue
        twins = finer.Twins([shapes[i] for i in alive], alive, names, [states[i] == state for i in alive], [line for _, line in some], [row[0] for row, _ in some], layer,
                             [called(lines[links[i][0]]) for i in alive], [row[1] for row, _ in some])
        samples = dict(zip(alive, twins.samples.tolist()))
        for i, (link, _) in twins.of.items():
            # A line listed with two sizes tapers from one to the other, and the list doesn't say where.
            d = nominal((some[i][0][4] + some[i][0][5]) / 2)
            for k in np.flatnonzero(link >= 0):
                found[int(link[k])].append((int(twins.spot[twins.first[i] + k]), d, i if state else -1 - i))
                by[int(link[k])][state] += 1
    return dict(found), {i: max(q, key=q.get) for i, q in by.items()}, samples


def main(twin, sources, out):
    listed, said = lists(sources), {**network.CREDIT}
    for layer, (lines, links, states) in mapped(twin).items():
        found, by, samples = beside(listed, layer, lines, links, states)
        miles = np.array([network.length(p) for *_, p in links])
        a, b, operator = [l[1] for l in links], [l[2] for l in links], [key(lines[l[0]].operator) for l in links]
        size = filled([together(found.get(i, []), samples.get(i, 0)) for i in range(len(links))], a, b, operator, miles)
        by = {i: by.get(i, "TX" if states[i] == "TX" else "") for i, q in enumerate(size) if q}
        for i, q in alike(size, found, samples, [lines[l[0]].feature for l in links], states, miles).items():
            size[i], by[i] = q, "same"
        for i, l in enumerate(links):
            if inches := lines[l[0]].inches:
                size[i], by[i] = (inches, 1, 1.0), lines[l[0]].by
        said[layer] = {"links": len(links), "mark": facts.mark(links), "called": [[i, name] for i, l in enumerate(links) if (name := called(lines[l[0]]))], "sizes": [[i, d, side, round(over, 3), by[i]] for i, q in enumerate(size) if q for d, side, over in [q]]}
        print(f"{layer}: {len(size) - size.count(None)} of {len(links)} links have a size, {sum(miles[i] for i in by):.0f} of {miles.sum():.0f} miles, and {sum(miles[i] for i, s in by.items() if s == 'same'):.0f} of them from the rest of their line", flush=True)
    with open(out, "wb") as f, gzip.GzipFile(fileobj=f, mode="wb", mtime=0, filename="") as z:
        z.write(json.dumps(said, separators=(",", ":")).encode())


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else os.path.join(HERE, "../../data/national/listed.json.gz"))
